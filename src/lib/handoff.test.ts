import { describe, expect, it } from 'vitest';
import type { SyncPeer, Track } from './api';
import { cut, pickTarget, placeOf } from './handoff';

const songs = (...titles: string[]) => titles.map((title) => ({ id: title, title }) as Track);
const peer = (id: string, playing: boolean, online = true) =>
  ({ id, online, now: { queue: songs('A'), index: 0, position: 0, playing } }) as SyncPeer;
const base = { target: null, dismissed: [] as string[], playingHere: false, pausedFor: 0 };

describe('pickTarget', () => {
  it('controls the device that plays while this one is silent', () => {
    expect(pickTarget([peer('phone', true)], base)).toBe('phone');
    expect(pickTarget([peer('phone', true)], { ...base, playingHere: true })).toBe(null);
    expect(pickTarget([peer('phone', false)], base)).toBe(null);
    expect(pickTarget([peer('phone', true, false)], base)).toBe(null);
  });
  it('stays on a paused device for a while', () => {
    const s = { ...base, target: 'phone' };
    expect(pickTarget([peer('phone', false)], s)).toBe('phone');
    expect(pickTarget([peer('phone', false)], { ...s, pausedFor: 3_600_000 })).toBe(null);
  });
  it('leaves devices alone the person let go of', () => {
    const s = { ...base, dismissed: ['phone'] };
    expect(pickTarget([peer('phone', true)], s)).toBe(null);
    expect(pickTarget([peer('phone', true), peer('tv', true)], s)).toBe('tv');
  });
});

describe('queues', () => {
  it('sends the part around the playing song', () => {
    const q = songs(...Array.from({ length: 400 }, (_, i) => `${i}`));
    const c = cut(q, 100);
    expect(c.start).toBe(80);
    expect(c.queue.length).toBe(150);
    expect(c.queue[c.index].title).toBe('100');
    expect(cut(q, 3)).toMatchObject({ start: 0, index: 3 });
  });
  it('finds the song meant when the queue just changed', () => {
    const q = songs('A', 'B', 'C', 'D');
    expect(placeOf(q, 2, 'C')).toBe(2);
    expect(placeOf(q, 3, 'C')).toBe(2);
    expect(placeOf(q, 0, 'D')).toBe(3);
    expect(placeOf(q, 1, 'gone')).toBe(-1);
    expect(placeOf(q, 1)).toBe(1);
  });
});
