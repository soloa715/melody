import { describe, expect, it } from 'vitest';
import {
  EQ_FREQUENCIES,
  EQ_PRESETS,
  dbToGain,
  replayGainFactor,
  sleepLabel,
  transitionLead,
} from './audio';

describe('audio helpers', () => {
  it('has a gain for every band in every preset', () => {
    for (const g of Object.values(EQ_PRESETS)) expect(g).toHaveLength(EQ_FREQUENCIES.length);
  });

  it('converts decibels', () => {
    expect(dbToGain(0)).toBe(1);
    expect(dbToGain(-20)).toBeCloseTo(0.1);
  });

  it('applies ReplayGain by mode with fallbacks and a cap', () => {
    const g = { track_gain: -6, album_gain: -3 };
    expect(replayGainFactor(g, 'off')).toBe(1);
    expect(replayGainFactor(g, 'track')).toBeCloseTo(dbToGain(-6));
    expect(replayGainFactor(g, 'album')).toBeCloseTo(dbToGain(-3));
    expect(replayGainFactor({ track_gain: -6 }, 'album')).toBeCloseTo(dbToGain(-6));
    expect(replayGainFactor({}, 'track', -2)).toBeCloseTo(dbToGain(-2));
    expect(replayGainFactor({ track_gain: 20 }, 'track')).toBeCloseTo(dbToGain(6));
  });

  it('picks when the next song starts', () => {
    expect(transitionLead({ crossfade: 6, gapless: true }, true)).toBe(6);
    expect(transitionLead({ crossfade: 6, gapless: true }, false)).toBe(0.12);
    expect(transitionLead({ crossfade: 0, gapless: false }, true)).toBe(-1);
  });

  it('labels sleep timers', () => {
    expect(sleepLabel(29 * 60000 + 1)).toBe('30 min');
    expect(sleepLabel(90 * 60000)).toBe('1h 30m');
  });
});
