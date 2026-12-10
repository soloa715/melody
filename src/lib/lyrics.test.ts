import { describe, expect, it } from 'vitest';
import { currentLineIndex, parseLyrics, parseTimestamp, toStyledLrc } from './lyrics';

describe('parseTimestamp', () => {
  it('handles mm:ss, hh:mm:ss and seconds', () => {
    expect(parseTimestamp('01:02.50')).toBeCloseTo(62.5);
    expect(parseTimestamp('1:01:02')).toBe(3662);
    expect(parseTimestamp('62.5')).toBe(62.5);
    expect(parseTimestamp('ab')).toBeNull();
  });
});

describe('parseLyrics', () => {
  it('treats text without timestamps as unsynced', () => {
    const l = parseLyrics('Hello\n\nWorld');
    expect(l.synced).toBe(false);
    expect(l.lines.map((x) => x.text)).toEqual(['Hello', 'World']);
  });

  it('parses standard LRC with metadata, offset and repeated stamps', () => {
    const l = parseLyrics(
      '[ar:Someone]\n[offset:500]\n[00:10.00][00:30.00]Chorus line\n[00:20.00]Verse here',
    );
    expect(l.synced).toBe(true);
    expect(l.lines.map((x) => [x.start, x.text])).toEqual([
      [9.5, 'Chorus line'],
      [19.5, 'Verse here'],
      [29.5, 'Chorus line'],
    ]);
    // Estimated word timings stay inside the line.
    const w = l.lines[0].words;
    expect(w).toHaveLength(2);
    expect(w[0].start).toBe(9.5);
    expect(w[1].end).toBeLessThanOrEqual(19.5);
  });

  it('parses word-timed LRC', () => {
    const l = parseLyrics('[00:01.00]<00:01.00>Hi <00:01.50>there<00:02.20>');
    expect(l.lines[0].words).toEqual([
      { text: 'Hi', start: 1, end: 1.5 },
      { text: 'there', start: 1.5, end: 2.2 },
    ]);
  });

  it("parses Melody's styled format and round-trips it", () => {
    const src = '[00:05.00]<00:05.00,00:05.40>[c:#ff00aa][a:glow]Shine<00:05.40,00:06.00>on';
    const l = parseLyrics(src);
    expect(l.lines[0].words[0]).toEqual({
      text: 'Shine',
      start: 5,
      end: 5.4,
      color: '#ff00aa',
      anim: 'glow',
    });
    expect(parseLyrics(toStyledLrc(l)).lines).toEqual(l.lines);
  });

  it('finds the current line', () => {
    const l = parseLyrics('[00:01.00]a\n[00:05.00]b\n[00:09.00]c');
    expect(currentLineIndex(l, 0.5)).toBe(-1);
    expect(currentLineIndex(l, 5)).toBe(1);
    expect(currentLineIndex(l, 100)).toBe(2);
  });
});
