import { describe, expect, it } from 'vitest';
import { fitCards } from './fit';

describe('fitCards', () => {
  it('fills the row with whole cards', () => {
    for (const width of [500, 900, 1280, 1636, 2500]) {
      const card = fitCards(width, 30, 16);
      const shown = Math.floor((width + 16) / (card + 16));
      expect(card).toBeGreaterThanOrEqual(168);
      expect(width - (shown * (card + 16) - 16)).toBeLessThan(shown);
    }
  });
  it('makes a few cards larger, up to a limit', () => {
    expect(fitCards(1636, 6, 16)).toBe(259);
    expect(fitCards(1636, 2, 16)).toBe(260);
  });
  it('never gets wider than the row', () => {
    expect(fitCards(120, 5, 16)).toBe(120);
  });
});
