// Measures how loud songs are while they play, for volume levelling. Streamed songs carry
// no ReplayGain tags, so Melody works the value out itself (the way ITU-R BS.1770 does:
// a filter that hears like an ear, blocks of sound, quiet blocks left out) and remembers
// it for the next time.

/** ReplayGain values say how far a song is from this loudness (LUFS). */
export const REFERENCE = -18;

const KEY = 'melody.loudness';
const KEEP = 4000;

/** Mean square of a block of samples. */
export function power(samples: Float32Array): number {
  let sum = 0;
  for (let i = 0; i < samples.length; i++) sum += samples[i] * samples[i];
  return samples.length ? sum / samples.length : 0;
}

const lufs = (p: number) => -0.691 + 10 * Math.log10(p);

/** The loudness of a song from the power of its blocks, or null when it's all silence. */
export function integrated(blocks: number[]): number | null {
  const mean = (list: number[]) => list.reduce((a, b) => a + b, 0) / list.length;
  const heard = blocks.filter((p) => p > 0 && lufs(p) > -70);
  if (!heard.length) return null;
  const floor = lufs(mean(heard)) - 10;
  const loud = heard.filter((p) => lufs(p) > floor);
  return loud.length ? lufs(mean(loud)) : null;
}

/** Collects what is heard of one song. */
export class Meter {
  private blocks: number[] = [];

  /** `volume` is the level the samples were already turned down to. */
  add(power: number, volume: number) {
    if (volume > 0.01) this.blocks.push(power / (volume * volume));
  }

  /** Seconds measured so far, at ten blocks a second. */
  get seconds() {
    return this.blocks.length / 10;
  }

  /** The gain in dB that brings the song to the reference, or null without sound. */
  gain(): number | null {
    const l = integrated(this.blocks);
    return l === null ? null : Math.round((REFERENCE - l) * 10) / 10;
  }
}

/** Gains measured before, by song; the ones measured longest ago make room. */
class Known {
  private map: Map<string, number> | null = null;

  private load() {
    if (this.map) return this.map;
    try {
      this.map = new Map(JSON.parse(localStorage.getItem(KEY) ?? '[]'));
    } catch {
      this.map = new Map();
    }
    return this.map;
  }

  get(id: string): number | null {
    return this.load().get(id) ?? null;
  }

  set(id: string, gain: number) {
    const m = this.load();
    m.delete(id);
    m.set(id, gain);
    for (const old of m.keys()) {
      if (m.size <= KEEP) break;
      m.delete(old);
    }
    try {
      localStorage.setItem(KEY, JSON.stringify([...m]));
    } catch {
      /* storage full or unavailable */
    }
  }
}

export const measured = new Known();
