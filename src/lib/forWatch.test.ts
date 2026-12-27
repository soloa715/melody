import { expect, it } from 'vitest';
import type { Track } from './api';
import { forWatch } from './forWatch';

const track = (uri: string, more: Partial<Track> = {}) =>
  ({
    uri,
    title: 'Song',
    artist: 'Singer',
    duration: 200.4,
    art: null,
    source: 'x',
    ...more,
  }) as Track;

it('sends the watch only songs it can find by itself', () => {
  const got = forWatch([
    track('find:t=Song&a=Singer', { art: 'https://x/cover.jpg' }),
    track('/music/song.mp3', { source: 'local' }),
    track('subsonic://1/2'),
    track('youtube:abc', { art: 'art://local' }),
  ]);
  expect(got).toEqual([
    { u: 'find:t=Song&a=Singer', t: 'Song', a: 'Singer', d: 200, c: 'https://x/cover.jpg' },
    { u: 'youtube:abc', t: 'Song', a: 'Singer', d: 200, c: null },
  ]);
});
