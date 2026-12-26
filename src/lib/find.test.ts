import { describe, expect, it } from 'vitest';
import type { Item, Track } from './api';
import { alreadyIn, mainArtist, pickAlbum, pickArtist } from './find';

const item = (kind: string, title: string, subtitle = '') =>
  ({ id: title, kind, title, subtitle, art: null, source: 'catalog' }) as Item;
const song = (title: string, artist: string, uri = title) => ({ title, artist, uri }) as Track;

describe('finding pages by name', () => {
  it('takes the first of several artists', () => {
    expect(mainArtist('Daft Punk feat. Pharrell')).toBe('Daft Punk');
    expect(mainArtist('Fairuz - Topic')).toBe('Fairuz');
    expect(mainArtist('Lil Nas X')).toBe('Lil Nas X');
    expect(mainArtist('Malcolm X, Someone')).toBe('Malcolm X');
  });

  it('finds the artist, never someone with a similar name', () => {
    const items = [
      item('album', 'Beyonce'),
      item('artist', 'Beyoncé Tribute'),
      item('artist', 'Beyoncé'),
    ];
    expect(pickArtist(items, 'BEYONCE')?.title).toBe('Beyoncé');
    expect(pickArtist(items, 'Bey')).toBeNull();
    expect(pickArtist([item('artist', 'Tyler, The Creator')], 'Tyler, The Creator')).not.toBeNull();
  });

  it('finds the album by the right artist, also another edition', () => {
    const items = [
      item('album', 'Greatest Hits', 'Queen · 1981'),
      item('album', 'Discovery (Deluxe Edition)', 'Daft Punk · 2001'),
    ];
    expect(pickAlbum(items, 'Discovery', 'Daft Punk, Romanthony')?.title).toContain('Discovery');
    expect(pickAlbum(items, 'Greatest Hits', 'ABBA')).toBeNull();
  });

  it('knows a song by its address or its name', () => {
    const there = [
      song('One More Time', 'Daft Punk', 'youtube:1'),
      song('Aerodynamic', 'Daft Punk'),
    ];
    const again = song('One more time!', 'Daft Punk, Romanthony', 'youtube:2');
    expect(alreadyIn(there, [again, song('Digital Love', 'Daft Punk')])).toEqual([again]);
    expect(alreadyIn(there, [song('One More Time', 'Someone Else')])).toEqual([]);
  });
});
