import { expect, it } from 'vitest';
import type { Track } from './api';
import { DownloadQueue, WAITS, type Trouble } from './downloadQueue';

const song = (n: number) => ({ uri: `youtube:${n}`, title: `Song ${n}` }) as Track;

/** Runs a queue to its end; `answer` says what happens to a song at a time. */
function run(songs: number, answer: (n: number, now: number, tries: number) => Trouble | null) {
  const q = new DownloadQueue();
  for (let i = 0; i < songs; i++) q.add(song(i));
  const done: number[] = [];
  const tries = new Map<number, number>();
  let now = 1;
  for (let step = 0; step < 5000; step++) {
    const e = q.take(now);
    if (!e) {
      if (!q.waiting.length) break;
      now = q.pausedUntil;
      continue;
    }
    const n = Number(e.track.uri.slice(8));
    tries.set(n, (tries.get(n) ?? 0) + 1);
    now += 1000;
    const t = answer(n, now, tries.get(n)!);
    if (t) q.didnt(e, t, now);
    else {
      done.push(n);
      q.worked();
    }
  }
  return { q, done, now };
}

const gone: Trouble = { why: 'gone', everything: false };
const bot: Trouble = { why: 'YouTube wants a pause', everything: true };

it('downloads all 150 songs when YouTube wants a pause after 120', () => {
  const pause = [120_000, 400_000];
  const { q, done } = run(150, (_, now) => (now > pause[0] && now < pause[1] ? bot : null));
  expect(new Set(done).size).toBe(150);
  expect(done.length).toBe(150);
  expect(q.failed).toEqual([]);
});

it('tries a song that failed again after the others, and names the ones that stay bad', () => {
  const { q, done } = run(150, (n, _, tries) =>
    n === 7 || n === 50 || (n === 90 && tries === 1) ? gone : null,
  );
  expect(done.length).toBe(148);
  expect(done[done.length - 1]).toBe(90);
  expect(q.failed.map((f) => f.track.title)).toEqual(['Song 7', 'Song 50']);
});

it('waits instead of giving up when many songs in a row fail without a clear reason', () => {
  const { q, done } = run(60, (_, now) => (now > 20_000 && now < 90_000 ? gone : null));
  expect(new Set(done).size).toBe(60);
  expect(q.failed).toEqual([]);
});

it('ends when everything that is left is bad', () => {
  const { q, done } = run(20, (n) => (n >= 10 ? gone : null));
  expect(done.length).toBe(10);
  expect(q.failed.length).toBe(10);
});

it("doesn't wait for songs that YouTube surely doesn't have", () => {
  const { q, done, now } = run(20, (n) => (n < 8 ? { ...gone, sure: true } : null));
  expect(done.length).toBe(12);
  expect(q.failed.length).toBe(8);
  expect(now).toBeLessThan(30_000);
});

it('waits longer each time', () => {
  const q = new DownloadQueue();
  q.add(song(1));
  let now = 0;
  for (const wait of [...WAITS, WAITS[WAITS.length - 1]]) {
    q.didnt(q.take(now)!, bot, now);
    expect(q.pausedUntil - now).toBe(wait);
    expect(q.take(now + wait - 1)).toBeNull();
    now += wait;
  }
});
