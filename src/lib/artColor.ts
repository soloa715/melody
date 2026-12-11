// Picks an accent colour from album art: the most common vivid hue, brightened so it
// reads well on a dark background.

export function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
  r /= 255;
  g /= 255;
  b /= 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const l = (max + min) / 2;
  if (max === min) return [0, 0, l];
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h = max === r ? (g - b) / d + (g < b ? 6 : 0) : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  h *= 60;
  return [h, s, l];
}

/** RGBA pixels → a CSS colour, or null when the picture is grey. */
export function pickAccent(px: Uint8ClampedArray | number[]): string | null {
  const buckets = new Array(36).fill(0);
  const sat = new Array(36).fill(0);
  for (let i = 0; i + 3 < px.length; i += 4) {
    if (px[i + 3] < 128) continue;
    const [h, s, l] = rgbToHsl(px[i], px[i + 1], px[i + 2]);
    if (s < 0.25 || l < 0.12 || l > 0.92) continue;
    const b = Math.floor(h / 10) % 36;
    // Vivid pixels count more than dull ones.
    buckets[b] += s;
    sat[b] += s;
  }
  let best = -1;
  let score = 0;
  for (let b = 0; b < 36; b++) {
    // Smooth over neighbouring buckets so hue edges don't split a colour.
    const v = buckets[b] + 0.5 * (buckets[(b + 35) % 36] + buckets[(b + 1) % 36]);
    if (v > score) {
      score = v;
      best = b;
    }
  }
  if (best < 0 || score < 2) return null;
  const hue = best * 10 + 5;
  const s = Math.min(95, Math.max(55, Math.round((sat[best] / Math.max(1, buckets[best])) * 100)));
  return `hsl(${hue} ${s}% 62%)`;
}

/** Loads an image (served with CORS) and picks its accent colour. */
export function accentFromImage(url: string): Promise<string | null> {
  return new Promise((resolve) => {
    const img = new Image();
    img.crossOrigin = 'anonymous';
    img.onload = () => {
      try {
        const c = document.createElement('canvas');
        c.width = c.height = 40;
        const g = c.getContext('2d', { willReadFrequently: true });
        if (!g) return resolve(null);
        g.drawImage(img, 0, 0, 40, 40);
        resolve(pickAccent(g.getImageData(0, 0, 40, 40).data));
      } catch {
        resolve(null);
      }
    };
    img.onerror = () => resolve(null);
    img.src = url;
  });
}
