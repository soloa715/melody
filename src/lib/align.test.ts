import { describe, expect, it } from 'vitest';
import { align, languageOf, MARK } from './align';
import { parseLyrics } from './lyrics';

/** What a speech model writes: each word lasts 0.4 s, lines start at the given times. */
const heard = (lines: [number, string][]) =>
  parseLyrics(
    lines
      .map(
        ([at, text]) =>
          `[${at}]` +
          text
            .split(' ')
            .map((w, i) => `<${(at + i * 0.4).toFixed(2)},${(at + i * 0.4 + 0.4).toFixed(2)}>${w}`)
            .join(' '),
      )
      .join('\n'),
  );

const timesOf = (a: { text: string } | null) =>
  parseLyrics(a!.text)
    .lines.filter((l) => l.words.length)
    .map((l) => [l.start, l.text]);

const SHEET = `[Verse 1]
Paper boats across the river
Lanterns floating out of view

[Chorus]
Carry me over the water
Carry me home to you`;

describe('align', () => {
  it('times a plain sheet of lyrics, misheard words included', () => {
    const a = align(
      parseLyrics(SHEET),
      heard([
        [10, 'paper boat across a river'],
        [14, 'lantern floating out of you'],
        [20, 'Carry me over the water'],
        [24, 'Carry me home to you'],
      ]),
    );
    expect(timesOf(a)).toEqual([
      [10, 'Paper boats across the river'],
      [14, 'Lanterns floating out of view'],
      [20, 'Carry me over the water'],
      [24, 'Carry me home to you'],
    ]);
    expect(a!.text.startsWith(MARK)).toBe(true);
    expect(a!.heard).toBeGreaterThan(0.8);
  });

  it('replaces wrong times and keeps word styles', () => {
    const a = align(
      parseLyrics(
        '[00:01.00]<1,1.5>[c:#ff0000]Paper <1.5,2>boats across\n[00:03.00]Lanterns floating',
      ),
      heard([
        [31, 'paper boats across'],
        [35, 'lanterns floating'],
      ]),
    );
    expect(timesOf(a).map((x) => x[0])).toEqual([31, 35]);
    expect(parseLyrics(a!.text).lines.find((l) => l.words.length)!.words[0].color).toBe('#ff0000');
  });

  it('puts a line nobody heard between its neighbours', () => {
    const a = align(
      parseLyrics('Paper boats across the river\nSilver moonlight\nCarry me over the water'),
      heard([
        [10, 'paper boats across the river'],
        [16, 'carry me over the water'],
      ]),
    );
    const at = timesOf(a).map((x) => x[0] as number);
    expect(at[1]).toBeGreaterThanOrEqual(12);
    expect(at[1]).toBeLessThan(16);
  });

  it('gives each repeat of a chorus its own time', () => {
    const chorus = 'Carry me over the water';
    const a = align(
      parseLyrics(`${chorus}\nPaper boats across the river\n${chorus}`),
      heard([
        [5, chorus],
        [12, 'paper boats across the river'],
        [40, chorus],
      ]),
    );
    expect(timesOf(a).map((x) => x[0])).toEqual([5, 12, 40]);
    // The long break shows as one.
    expect(parseLyrics(a!.text).lines.some((l) => !l.words.length && l.start > 13)).toBe(true);
  });

  it('refuses lyrics of another song', () => {
    const other = heard([[10, 'nothing here sounds anything like those lines']]);
    expect(align(parseLyrics(SHEET), other)).toBeNull();
  });

  it('matches Arabic with and without vowel marks, and languages without spaces', () => {
    const ar = align(
      parseLyrics('يا قَلْبي أنا\nطال الليل'),
      heard([
        [8, 'يا قلبي انا'],
        [12, 'طال الليل'],
      ]),
    );
    expect(timesOf(ar)).toEqual([
      [8, 'يا قَلْبي أنا'],
      [12, 'طال الليل'],
    ]);
    const ja = align(
      parseLyrics('夜の川を渡る\n灯りが揺れる'),
      parseLyrics('[8]夜の川を渡る\n[14]明かりが揺れる'),
    );
    const at = timesOf(ja).map((x) => x[0] as number);
    expect(at[0]).toBeCloseTo(8, 0);
    expect(at[1]).toBeGreaterThan(13);
  });

  it('never goes back in time', () => {
    const a = align(
      parseLyrics(
        'one more night (one more night)\nwe were dancing slowly\n- hey -\none more night',
      ),
      heard([
        [3, 'one more night one more'],
        [9, 'we were dancing slowly'],
        [30, 'one more night'],
      ]),
      40,
    );
    const starts = parseLyrics(a!.text).lines.flatMap((l) => [
      l.start,
      ...l.words.map((w) => w.start),
    ]);
    expect(starts).toEqual([...starts].sort((x, y) => x - y));
  });
});

describe('languageOf', () => {
  it('knows languages by their letters', () => {
    expect(languageOf('שלום לך')).toBe('he');
    expect(languageOf('يا قلبي')).toBe('ar');
    expect(languageOf('夜の川を渡る')).toBe('ja');
    expect(languageOf('hello')).toBe('');
  });
});
