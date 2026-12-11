import { describe, expect, it } from 'vitest';
import { pickAccent, rgbToHsl } from './artColor';

const fill = (n: number, rgb: [number, number, number]) =>
  Array.from({ length: n }, () => [...rgb, 255]).flat();

describe('album-art accent', () => {
  it('converts colours', () => {
    expect(rgbToHsl(255, 0, 0)).toEqual([0, 1, 0.5]);
    expect(rgbToHsl(0, 0, 255)[0]).toBe(240);
  });

  it('picks the dominant vivid hue and ignores greys', () => {
    const px = [...fill(50, [20, 20, 20]), ...fill(30, [30, 60, 220]), ...fill(5, [230, 40, 40])];
    expect(pickAccent(px)).toMatch(/^hsl\(2[2-3]5 /);
    expect(pickAccent(fill(100, [128, 128, 128]))).toBeNull();
  });
});
