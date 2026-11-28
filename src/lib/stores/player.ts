// Player Store - Audio playback state management

import { writable, derived, get } from 'svelte/store';
import { invoke } from '$utils/tauri';
import type {
  TrackInfo,
  PlaybackState,
  RepeatMode,
  QueueItem,
  Settings
} from '$lib/types';

// Core state
export const currentTrack = writable<TrackInfo | null>(null);
export const playbackState = writable<PlaybackState>('stopped');
export const position = writable(0); // seconds
export const duration = writable(0); // seconds
export const volume = writable(1);
export const isMuted = writable(false);
export const queue = writable<QueueItem[]>([]);
export const queueIndex = writable(-1);
export const shuffle = writable(false);
export const repeatMode = writable<RepeatMode>('off');
export const crossfade = writable(0);
export const equalizer = writable<number[]>([0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);

// Derived state
export const progress = derived([position, duration], ([$pos, $dur]) =>
  $dur > 0 ? $pos / $dur : 0
);

export const formattedPosition = derived(position, ($pos) => formatTime($pos));
export const formattedDuration = derived(duration, ($dur) => formatTime($dur));
export const formattedRemaining = derived([position, duration], ([$pos, $dur]) =>
  formatTime(Math.max(0, $dur - $pos))
);

export const currentQueueItem = derived([queue, queueIndex], ([$queue, $idx]) =>
  $idx >= 0 && $idx < $queue.length ? $queue[$idx] : null
);

export const nextQueueItem = derived([queue, queueIndex], ([$queue, $idx]) =>
  $idx + 1 < $queue.length ? $queue[$idx + 1] : null
);

export const prevQueueItem = derived([queue, queueIndex], (($queue, $idx)) =>
  $idx > 0 ? $queue[$idx - 1] : null
);

// Actions
export async function play(track?: TrackInfo) {
  if (track) {
    await invoke('play', { track });
    currentTrack.set(track);
    playbackState.set('playing');
  } else {
    const current = get(currentTrack);
    if (current) {
      // Resume
      playbackState.set('playing');
    }
  }
}

export async function pause() {
  await invoke('pause');
  playbackState.set('paused');
}

export async function stop() {
  await invoke('stop');
  playbackState.set('stopped');
  position.set(0);
}

export async function togglePlay() {
  const state = get(playbackState);
  if (state === 'playing') {
    await pause();
  } else {
    await play();
  }
}

export async function seek(pos: number) {
  await invoke('seek', { position: pos });
  position.set(pos);
}

export async function seekRelative(delta: number) {
  const newPos = Math.max(0, Math.min(get(duration), get(position) + delta));
  await seek(newPos);
}

export async function setVolume(vol: number) {
  const clamped = Math.max(0, Math.min(1, vol));
  await invoke('set_volume', { volume: clamped });
  volume.set(clamped);
}

export async function toggleMute() {
  const muted = get(isMuted);
  if (muted) {
    await setVolume(get(volume) || 1);
  } else {
    await setVolume(0);
  }
  isMuted.set(!muted);
}

export async function nextTrack() {
  const track = await invoke<TrackInfo | null>('next_track');
  if (track) {
    currentTrack.set(track);
    playbackState.set('playing');
    position.set(0);
    // Update queue index
    queueIndex.update(i => i + 1);
  }
}

export async function prevTrack() {
  const track = await invoke<TrackInfo | null>('prev_track');
  if (track) {
    currentTrack.set(track);
    playbackState.set('playing');
    position.set(0);
    queueIndex.update(i => Math.max(0, i - 1));
  }
}

export async function setQueue(tracks: TrackInfo[]) {
  const items: QueueItem[] = tracks.map(t => ({ track: t, added_at: Date.now() }));
  queue.set(items);
  queueIndex.set(0);
  if (items.length > 0) {
    await invoke('set_queue', { tracks: items.map(i => i.track) });
    await play(items[0].track);
  }
}

export async function addToQueue(track: TrackInfo) {
  queue.update(q => [...q, { track, added_at: Date.now() }]);
}

export async function removeFromQueue(index: number) {
  queue.update(q => q.filter((_, i) => i !== index));
}

export async function clearQueue() {
  queue.set([]);
  queueIndex.set(-1);
}

export async function reorderQueue(from: number, to: number) {
  queue.update(q => {
    const newQ = [...q];
    const [item] = newQ.splice(from, 1);
    newQ.splice(to, 0, item);
    return newQ;
  });
}

export async function toggleShuffle() {
  const newShuffle = !get(shuffle);
  shuffle.set(newShuffle);
  await invoke('set_shuffle', { enabled: newShuffle });
}

export async function setRepeatMode(mode: RepeatMode) {
  repeatMode.set(mode);
  await invoke('set_repeat_mode', { mode });
}

export async function cycleRepeatMode() {
  const modes: RepeatMode[] = ['off', 'all', 'one'];
  const current = get(repeatMode);
  const next = modes[(modes.indexOf(current) + 1) % modes.length];
  await setRepeatMode(next);
}

// Initialize from backend
export async function initPlayer() {
  try {
    const [track, state, vol, shuf, rep, pos, dur] = await Promise.all([
      invoke<TrackInfo | null>('get_current_track'),
      invoke<PlaybackState>('get_playback_state'),
      invoke<number>('get_volume'),
      invoke<boolean>('get_shuffle'),
      invoke<RepeatMode>('get_repeat_mode'),
      invoke<number>('get_position'),
      invoke<number>('get_duration'),
    ]);

    if (track) currentTrack.set(track);
    playbackState.set(state);
    volume.set(vol);
    shuffle.set(shuf);
    repeatMode.set(rep);
    position.set(pos);
    duration.set(dur);

    const q = await invoke<TrackInfo[]>('get_queue');
    if (q.length > 0) {
      queue.set(q.map(t => ({ track: t, added_at: Date.now() })));
      // Find current index
      if (track) {
        const idx = q.findIndex(t => t.id === track.id);
        queueIndex.set(Math.max(0, idx));
      }
    }
  } catch (e) {
    console.error('Failed to init player:', e);
  }
}

// Position polling (call from component onMount)
let positionInterval: ReturnType<typeof setInterval> | null = null;

export function startPositionPolling(intervalMs = 500) {
  if (positionInterval) return;
  positionInterval = setInterval(async () => {
    if (get(playbackState) === 'playing') {
      try {
        const pos = await invoke<number>('get_position');
        position.set(pos);
      } catch {
        // Ignore errors during polling
      }
    }
  }, intervalMs);
}

export function stopPositionPolling() {
  if (positionInterval) {
    clearInterval(positionInterval);
    positionInterval = null;
  }
}

function formatTime(seconds: number): string {
  if (!isFinite(seconds) || seconds < 0) return '0:00';
  const mins = Math.floor(seconds / 60);
  const secs = Math.floor(seconds % 60);
  return `${mins}:${secs.toString().padStart(2, '0')}`;
}