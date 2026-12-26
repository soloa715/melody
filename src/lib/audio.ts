// Pure helpers and settings for the audio effects: equalizer presets, ReplayGain,
// crossfade timing. Kept free of DOM code so they can be unit-tested.

export const EQ_FREQUENCIES = [32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000];

export const EQ_PRESETS: Record<string, number[]> = {
  Flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  'Bass boost': [6, 5, 4, 2, 0, 0, 0, 0, 0, 0],
  'Bass cut': [-6, -5, -3, -1, 0, 0, 0, 0, 0, 0],
  'Treble boost': [0, 0, 0, 0, 0, 1, 2, 4, 5, 6],
  Vocal: [-2, -2, -1, 1, 3, 4, 3, 1, 0, -1],
  Rock: [5, 4, 2, -1, -2, -1, 2, 3, 4, 4],
  Pop: [-1, 1, 3, 4, 3, 0, -1, -1, 1, 2],
  Jazz: [3, 2, 1, 2, -1, -1, 0, 1, 2, 3],
  Classical: [4, 3, 2, 1, -1, -1, 0, 2, 3, 4],
  Electronic: [5, 4, 1, 0, -2, 1, 0, 2, 4, 5],
  'Hip-hop': [5, 4, 2, 3, -1, -1, 1, -1, 2, 3],
  Acoustic: [4, 3, 2, 1, 2, 2, 3, 3, 2, 1],
  Loudness: [5, 3, 0, 0, -1, 0, -1, -2, 3, 1],
  'Late night': [-3, -2, -1, 1, 2, 2, 1, -1, -2, -3],
};

export type ReplayGainMode = 'off' | 'track' | 'album';
export type VisualizerMode = 'off' | 'bars' | 'wave' | 'circle';

export interface AudioSettings {
  eqOn: boolean;
  eq: number[];
  preset: string;
  /** Overall level before the EQ, in dB, to make room for boosts. */
  preamp: number;
  /** Seconds of overlap between songs; 0 turns crossfade off. */
  crossfade: number;
  /** Start the next song right as the current one ends, with no silence. */
  gapless: boolean;
  replayGain: ReplayGainMode;
  /** dB added to ReplayGain values (and used for songs without them). */
  rgPreamp: number;
  speed: number;
  visualizer: VisualizerMode;
  /** After a song picked on its own, play songs with the same vibe. */
  vibe: boolean;
  /** Keep playing similar songs when a playlist or album ends. */
  autoDj: boolean;
  /** Karaoke: how much of the voice is taken out, 0 (off) to 1. */
  karaoke: number;
}

export const DEFAULT_AUDIO: AudioSettings = {
  eqOn: false,
  eq: EQ_PRESETS.Flat.slice(),
  preset: 'Flat',
  preamp: 0,
  crossfade: 0,
  gapless: true,
  replayGain: 'track',
  rgPreamp: 0,
  speed: 1,
  visualizer: 'bars',
  vibe: true,
  autoDj: false,
  karaoke: 0,
};

const KEY = 'melody.audio';

export function loadAudio(): AudioSettings {
  try {
    const s = JSON.parse(localStorage.getItem(KEY) ?? '{}');
    const out = { ...DEFAULT_AUDIO, ...s };
    // Until 0.10 levelling only worked for tagged files and was off unless turned on.
    if (!('karaoke' in s)) out.replayGain = s.replayGain === 'album' ? 'album' : 'track';
    if (!Array.isArray(out.eq) || out.eq.length !== EQ_FREQUENCIES.length)
      out.eq = DEFAULT_AUDIO.eq.slice();
    return out;
  } catch {
    return { ...DEFAULT_AUDIO, eq: DEFAULT_AUDIO.eq.slice() };
  }
}

export function saveAudio(s: AudioSettings) {
  try {
    localStorage.setItem(KEY, JSON.stringify(s));
  } catch {
    /* storage unavailable */
  }
}

export const dbToGain = (db: number) => Math.pow(10, db / 20);

/** ReplayGain aims for a quiet level that leaves room for classical music. This brings
 *  songs to about where streaming services play them (-14 LUFS). */
export const LEVEL_BOOST = 4;

/** The volume factor ReplayGain asks for, capped so loud boosts can't clip badly. */
export function replayGainFactor(
  gains: { track_gain?: number | null; album_gain?: number | null },
  mode: ReplayGainMode,
  preamp = 0,
): number {
  if (mode === 'off') return 1;
  const t = gains.track_gain ?? null;
  const a = gains.album_gain ?? null;
  const gain = mode === 'album' ? (a ?? t) : (t ?? a);
  const db = gain === null ? 0 : gain + LEVEL_BOOST;
  return Math.min(dbToGain(db + preamp), dbToGain(6));
}

/** How long before the end the next song should start (seconds), or -1 to wait for "ended". */
export function transitionLead(s: Pick<AudioSettings, 'crossfade' | 'gapless'>, canFade: boolean) {
  if (s.crossfade > 0 && canFade) return s.crossfade;
  return s.gapless ? 0.12 : -1;
}

/** Time left on a sleep timer, formatted for a button label. */
export function sleepLabel(msLeft: number): string {
  const m = Math.ceil(msLeft / 60000);
  return m >= 60 ? `${Math.floor(m / 60)}h ${m % 60}m` : `${m} min`;
}
