import { describe, expect, it } from 'vitest';
import { integrated, Meter, power } from './loudness';

const at = (lufs: number) => 10 ** ((lufs + 0.691) / 10);

describe('loudness', () => {
  it('measures power', () => {
    expect(power(new Float32Array([0.5, -0.5]))).toBeCloseTo(0.25);
    expect(power(new Float32Array())).toBe(0);
  });

  it('leaves silence and quiet passages out', () => {
    expect(integrated([at(-10), at(-10), 0, at(-80), at(-40)])).toBeCloseTo(-10);
    expect(integrated([0, 0])).toBeNull();
  });

  it('gives the same gain at any volume, and none while muted', () => {
    const full = new Meter();
    const half = new Meter();
    const muted = new Meter();
    for (let i = 0; i < 100; i++) {
      full.add(at(-9), 1);
      half.add(at(-9) * 0.25, 0.5);
      muted.add(0, 0);
    }
    expect(full.gain()).toBe(-9);
    expect(half.gain()).toBe(-9);
    expect(full.seconds).toBe(10);
    expect(muted.gain()).toBeNull();
  });
});
