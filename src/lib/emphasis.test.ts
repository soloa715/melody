import { describe, expect, it } from 'vitest';
import { findEmphasis, normWord } from './emphasis';
import { parseLyrics } from './lyrics';

const picked = (text: string, title = '') => {
  const l = parseLyrics(text);
  return findEmphasis(l, title).map((line, i) =>
    line.flatMap((e, w) => (e ? [l.lines[i].words[w].text] : [])),
  );
};

describe('findEmphasis', () => {
  it('picks title words and words with a feeling, and leaves plain lines alone', () => {
    expect(
      picked(
        "[00:01]We're up all night to get lucky\n[00:05]And so it was\n[00:09]My heart, it burns",
        'Get Lucky (feat. Pharrell Williams)',
      ),
    ).toEqual([['night', 'lucky'], [], ['burns']]);
  });

  it('works for Arabic, with the article and vowel marks', () => {
    expect(normWord('القَلْب')).toBe('قلب');
    expect(picked('[00:01]يا حبيبي تعال')).toEqual([['حبيبي']]);
  });

  it('picks words the singer holds, only when the timing is real', () => {
    const timed =
      '[00:01]<00:01.0>walk <00:01.3>with <00:01.6>me <00:01.9>through <00:02.2>town <00:05.0>';
    expect(picked(timed)).toEqual([['town']]);
    expect(picked('[00:01]walk with me through town')).toEqual([[]]);
  });

  it('never touches lines that were styled by hand', () => {
    expect(picked('[00:01]<00:01,00:02>[a:glow]my <00:02,00:03>love')).toEqual([[]]);
  });

  it('keeps most words plain', () => {
    expect(picked('[00:01]love fire night heart star rain')[0]).toHaveLength(1);
  });
});
