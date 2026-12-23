import { describe, expect, it } from 'vitest';
import type { Track } from './api';
import { buildMixes, seededShuffle } from './mixes';

const NOW = 1_800_000_000;
const song = (id: number, extra: Partial<Track> = {}) =>
  ({
    id: `t${id}`,
    source: 'local',
    artist: `a${id}`,
    play_count: 0,
    last_played: null,
    favorite: false,
    ...extra,
  }) as Track;
const many = (n: number, extra: Partial<Track> = {}, from = 0) =>
  Array.from({ length: n }, (_, i) => song(from + i, extra));
const ids = (tracks: Track[]) => buildMixes(tracks, NOW).map((m) => m.id);

describe('buildMixes', () => {
  it('makes nothing from a handful of songs', () => {
    expect(ids(many(3))).toEqual([]);
  });

  it('sorts songs into mixes by how they were played', () => {
    const long = { play_count: 1, last_played: NOW - 60 * 86400 };
    expect(ids([...many(4), ...many(4, long, 10)])).toEqual(['fresh', 'rediscover', 'all']);
    expect(ids(many(4, { favorite: true, play_count: 9, last_played: NOW, artist: 'X' }))).toEqual([
      'repeat',
      'liked',
      'artist:X',
      'all',
    ]);
  });

  it('leaves radio and podcasts out', () => {
    expect(ids(many(9, { source: 'radio' }))).toEqual([]);
  });

  it('stays the same all day', () => {
    const list = many(30);
    expect(buildMixes(list, NOW)).toEqual(buildMixes(list, NOW + 60));
    expect(seededShuffle(list, 1)).not.toEqual(seededShuffle(list, 2));
  });
});
