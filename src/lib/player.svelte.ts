// The audio player. Playback happens in the webview with two <audio> "decks", so the next
// song can start before the current one ends (crossfade and gapless playback). Each deck
// has its own ReplayGain and fade gain; both feed one Web Audio chain:
//   deck → ReplayGain → fade → karaoke → preamp → 10 EQ bands → analyser (visualizer) →
//   speakers.
// A side branch before ReplayGain measures each song's loudness (see loudness.ts).
// Audio comes from the local media server (see api.streamUrl).

import { api, artUrl, isExternal, isLive, isYtdlp, onEvent, streamUrl, type Track } from './api';
import { measured, Meter, power } from './loudness';
import { ytdlp } from './ytdlp.svelte';
import {
  EQ_FREQUENCIES,
  EQ_PRESETS,
  dbToGain,
  loadAudio,
  replayGainFactor,
  saveAudio,
  transitionLead,
  type AudioSettings,
} from './audio';

export type RepeatMode = 'off' | 'all' | 'one';

export { EQ_FREQUENCIES };

interface Deck {
  audio: HTMLAudioElement;
  rg: GainNode | null;
  fade: GainNode | null;
  /** Hears the song before any gain, to measure its loudness. */
  ear: AnalyserNode | null;
}

const STORAGE_KEY = 'melody.player';
/** Where the song is, saved often; the queue is large and saved only when it changes. */
const PLACE_KEY = 'melody.player.place';
/** Songs of a long queue that are remembered, from a little before the current one. */
const SAVED_QUEUE = 1500;
const SAVED_BEFORE = 200;
/** Songs in a row that may fail before Melody stops trying (no internet, for example). */
const MAX_FAILURES = 5;

function shuffled<T>(arr: T[]): T[] {
  const a = arr.slice();
  for (let i = a.length - 1; i > 0; i--) {
    const j = Math.floor(Math.random() * (i + 1));
    [a[i], a[j]] = [a[j], a[i]];
  }
  return a;
}

/** Plays YouTube songs in YouTube's official embedded player (see outside.svelte.ts).
 * Only used when yt-dlp isn't installed; with yt-dlp, YouTube plays as normal audio. */
export interface VideoEngine {
  load(t: Track, autoplay: boolean, startAt: number): void;
  play(): void;
  pause(): void;
  seek(t: number): void;
  setVolume(v: number): void;
  stop(): void;
}

export const isVideo = (t?: Track | null) =>
  t?.source === 'youtube' && ytdlp.status !== null && !ytdlp.ready;

class Player {
  queue = $state<Track[]>([]);
  index = $state(-1);
  playing = $state(false);
  buffering = $state(false);
  position = $state(0);
  duration = $state(0);
  volume = $state(0.8);
  muted = $state(false);
  shuffle = $state(false);
  repeat = $state<RepeatMode>('off');
  error = $state<string | null>(null);

  /** Equalizer, crossfade, ReplayGain, speed and visualizer settings. */
  fx = $state<AudioSettings>(loadAudio());
  /** A-B loop points in seconds. */
  loopA = $state<number | null>(null);
  loopB = $state<number | null>(null);
  /** Sleep timer: when to stop (ms timestamp), or stop at the end of the current song. */
  sleepAt = $state<number | null>(null);
  sleepEndOfTrack = $state(false);

  current = $derived<Track | null>(this.queue[this.index] ?? null);
  hasNext = $derived(this.index < this.queue.length - 1 || this.repeat === 'all');

  private decks: [Deck, Deck];
  private active = 0;
  private ctx: AudioContext | null = null;
  private eq: BiquadFilterNode[] = [];
  private preamp: GainNode | null = null;
  analyser: AnalyserNode | null = null;
  /** Track id already loading on the idle deck, ready for the transition. */
  private preloadedId: string | null = null;
  private fadeTimer: ReturnType<typeof setTimeout> | null = null;
  private sleepFactor = 1;

  /** The deck that is playing now. */
  get audio(): HTMLAudioElement {
    return this.decks[this.active].audio;
  }

  private get idle(): Deck {
    return this.decks[1 - this.active];
  }

  /** Queue order before shuffle was switched on, to restore it when switched off. */
  private unshuffled: Track[] | null = null;
  private counted = false;
  private loadedId: string | null = null;
  private saveTimer: ReturnType<typeof setTimeout> | null = null;

  constructor() {
    const make = (): Deck => {
      const a = document.createElement('audio');
      a.crossOrigin = 'anonymous';
      a.preload = 'auto';
      // Events from the idle deck (a preloading or fading-out song) are ignored.
      const on = (name: string, fn: () => void) =>
        a.addEventListener(name, () => {
          if (a === this.audio && !this.usingVideo) fn();
        });
      on('play', () => (this.playing = true));
      on('pause', () => {
        this.playing = false;
        this.save();
      });
      on('waiting', () => (this.buffering = true));
      on('playing', () => {
        this.buffering = false;
        this.error = null;
      });
      on('canplay', () => (this.buffering = false));
      on('durationchange', () => {
        this.duration = isFinite(a.duration) ? a.duration : (this.current?.duration ?? 0);
      });
      on('timeupdate', () => {
        // Really playing again: earlier trouble is over.
        if (a.currentTime > 2 && this.playing) this.failures = 0;
        this.onTime();
      });
      on('ended', () => this.onEnded());
      on('error', () => this.onFailed());
      return { audio: a, rg: null, fade: null, ear: null };
    };
    this.decks = [make(), make()];
    setInterval(() => this.tick(), 100);
    this.setupMediaSession();
    onEvent<string>('media-key', (k) => {
      if (this.elsewhere?.key(k)) return;
      if (k === 'toggle') this.toggle();
      else if (k === 'next') this.next();
      else if (k === 'previous') this.prev();
      else if (k === 'stop') this.pause();
    });
  }

  // ---------- songs that don't load ----------

  /** The user wants music now, even if the current song isn't playing yet. */
  private wanted = false;
  /** Songs that failed one after the other. */
  private failures = 0;
  /** How often the current song was tried again. */
  private tries = 0;
  /** Told when a song was skipped because it couldn't be played; set by the app. */
  onSkipped: ((t: Track, why: string) => void) | null = null;
  /** Whether a song plays without internet; set by the app. */
  hasCopy: ((t: Track) => boolean) | null = null;

  /** The current song's audio didn't load or broke off: try another address, then another
   *  recording, then go on to the next song. */
  private async onFailed() {
    // The same failure can be told twice: by the audio element and by its play().
    if (this.handling === this.turn) return;
    const turn = (this.handling = ++this.turn);
    const t = this.current;
    const at = this.position;
    this.buffering = false;
    this.playing = false;
    if (!t) return;
    if (!this.wanted) {
      this.error = `Can't play "${t.title}"`;
      return;
    }
    const still = () => turn === this.turn && this.current?.id === t.id && this.wanted;
    const online = isYtdlp(t) || t.source === 'main';
    let everything = false;
    if (this.tries < (online ? 2 : 1)) {
      const again = this.tries++ > 0;
      this.buffering = true;
      const [got] = await Promise.all([
        online ? api.songFailed(t.uri, again).catch(() => null) : null,
        new Promise((r) => setTimeout(r, 800)),
      ]);
      if (!still()) return;
      if (got?.why) this.lastWhy = got.why;
      if (!got || got.playable) return this.load(true, at > 1 && !isLive(t) ? at : 0);
      this.buffering = false;
      everything = got.everything;
    }
    const why = this.lastWhy;
    this.error = why ? `"${t.title}": ${why}` : `Can't play "${t.title}"`;
    // Nothing from the internet plays now: only go on if the next song is on this device.
    const next = this.queue[this.index + 1];
    const go = !everything || (!!next && !!this.hasCopy?.(next));
    const more = this.hasNext || this.endless;
    if (go && this.repeat !== 'one' && more && ++this.failures < MAX_FAILURES) {
      await new Promise((r) => setTimeout(r, 1200));
      if (!still()) return;
      this.onSkipped?.(t, why);
      this.next(true);
      return;
    }
    this.failures = 0;
    this.wanted = false;
  }

  /** Goes up with every load and failure, so an old one stops mattering. */
  private turn = 1;
  /** The failure being dealt with, as its turn. */
  private handling = 0;
  private lastWhy = '';

  /** Restores the last session. Call once the media server address is known. */
  init() {
    this.restore();
  }

  /** Current time read straight from the element, for smooth animation (timeupdate is ~4 Hz). */
  now(): number {
    return this.pos;
  }

  // ---------- Web Audio ----------

  private ensureGraph() {
    if (this.ctx) {
      if (this.ctx.state === 'suspended') this.ctx.resume();
      return;
    }
    try {
      const ctx = new AudioContext();
      this.preamp = ctx.createGain();
      this.eq = EQ_FREQUENCIES.map((f, i) => {
        const b = ctx.createBiquadFilter();
        b.type = i === 0 ? 'lowshelf' : i === EQ_FREQUENCIES.length - 1 ? 'highshelf' : 'peaking';
        b.frequency.value = f;
        b.Q.value = 1.1;
        b.gain.value = 0;
        return b;
      });
      this.analyser = ctx.createAnalyser();
      this.analyser.fftSize = 2048;
      this.analyser.smoothingTimeConstant = 0.75;
      const voice = this.karaokeStage(ctx, this.preamp);
      for (const d of this.decks) {
        const src = ctx.createMediaElementSource(d.audio);
        d.rg = ctx.createGain();
        d.fade = ctx.createGain();
        src.connect(d.rg);
        d.rg.connect(d.fade);
        d.fade.connect(voice);
        // The K-weighting of BS.1770: less bass, more presence, like an ear.
        const low = ctx.createBiquadFilter();
        low.type = 'highpass';
        low.frequency.value = 38;
        low.Q.value = -6;
        const high = ctx.createBiquadFilter();
        high.type = 'highshelf';
        high.frequency.value = 1500;
        high.gain.value = 4;
        d.ear = ctx.createAnalyser();
        d.ear.fftSize = 4096;
        src.connect(low).connect(high).connect(d.ear);
      }
      let node: AudioNode = this.preamp;
      for (const b of this.eq) {
        node.connect(b);
        node = b;
      }
      node.connect(this.analyser);
      this.analyser.connect(ctx.destination);
      this.ctx = ctx;
      this.applyEq();
      this.applyReplayGain(this.decks[this.active], this.current);
    } catch (e) {
      // Playback still works without the graph, just without EQ, crossfade and visualizer.
      console.warn('Web Audio unavailable', e);
    }
  }

  private dry: GainNode | null = null;
  private wet: GainNode | null = null;

  /** Lowers the voice: singers are usually in the middle of the stereo image, so what is
   *  the same left and right goes, except the bass and the very highs. */
  private karaokeStage(ctx: AudioContext, out: AudioNode): AudioNode {
    const input = ctx.createGain();
    // Mono songs become two equal channels, so the splitter always has both.
    input.channelCount = 2;
    input.channelCountMode = 'explicit';
    this.dry = ctx.createGain();
    this.wet = ctx.createGain();
    input.connect(this.dry).connect(out);

    const split = ctx.createChannelSplitter(2);
    const merge = ctx.createChannelMerger(2);
    input.connect(split);
    const gain = (v: number) => {
      const g = ctx.createGain();
      g.gain.value = v;
      return g;
    };
    const side = gain(1);
    const minus = gain(-1);
    split.connect(side, 0);
    split.connect(minus, 1);
    minus.connect(side);
    const mid = gain(0.5);
    split.connect(mid, 0);
    split.connect(mid, 1);
    const bass = ctx.createBiquadFilter();
    bass.type = 'lowpass';
    bass.frequency.value = 160;
    const air = ctx.createBiquadFilter();
    air.type = 'highpass';
    air.frequency.value = 9000;
    mid.connect(bass);
    mid.connect(air);
    for (const n of [side, bass, air]) {
      n.connect(merge, 0, 0);
      n.connect(merge, 0, 1);
    }
    merge.connect(this.wet).connect(out);
    this.applyKaraoke();
    return input;
  }

  private applyKaraoke() {
    const k = this.fx.karaoke;
    if (this.dry) this.dry.gain.value = 1 - k;
    if (this.wet) this.wet.gain.value = k;
  }

  /** Takes the voice out: 0 is off, 1 as much as possible. */
  setKaraoke(amount: number) {
    this.fx.karaoke = Math.max(0, Math.min(1, amount));
    this.applyKaraoke();
    this.saveFx();
  }

  // ---------- effects ----------

  private saveFx() {
    saveAudio($state.snapshot(this.fx) as AudioSettings);
  }

  private applyEq() {
    const on = this.fx.eqOn;
    this.eq.forEach((b, i) => (b.gain.value = on ? (this.fx.eq[i] ?? 0) : 0));
    if (this.preamp) this.preamp.gain.value = on ? dbToGain(this.fx.preamp) : 1;
  }

  setEqOn(on: boolean) {
    this.fx.eqOn = on;
    this.applyEq();
    this.saveFx();
  }

  setEqBand(i: number, db: number) {
    this.fx.eq[i] = db;
    this.fx.preset = 'Custom';
    this.fx.eqOn = true;
    this.applyEq();
    this.saveFx();
  }

  setPreset(name: string) {
    const g = EQ_PRESETS[name];
    if (!g) return;
    this.fx.eq = g.slice();
    this.fx.preset = name;
    this.fx.eqOn = name !== 'Flat' || this.fx.eqOn;
    this.applyEq();
    this.saveFx();
  }

  setPreampDb(db: number) {
    this.fx.preamp = db;
    this.applyEq();
    this.saveFx();
  }

  private applyReplayGain(d: Deck, t: Track | null) {
    if (!d.rg) return;
    d.rg.gain.cancelScheduledValues(0);
    d.rg.gain.value = t ? this.levelOf(t) : 1;
  }

  /** The volume factor that levels a song. */
  private levelOf(t: Track): number {
    const tagged = t.track_gain ?? t.album_gain ?? null;
    const gains = tagged === null ? { track_gain: measured.get(t.id) } : t;
    return replayGainFactor(gains, this.fx.replayGain, this.fx.rgPreamp);
  }

  private meter: { id: string; heard: Meter; saved: number } | null = null;
  private samples = new Float32Array(4096);

  /** Listens to a song without a known loudness (ten times a second). While it plays for
   *  the first time it can only be turned down, slowly, so the volume doesn't pump. */
  private measure(t: Track) {
    const d = this.decks[this.active];
    if (!d.ear || !d.rg || (t.track_gain ?? t.album_gain ?? null) !== null) return;
    if (this.meter?.id !== t.id) {
      if (measured.get(t.id) !== null) return;
      this.meter = { id: t.id, heard: new Meter(), saved: 0 };
    }
    const m = this.meter!;
    d.ear.getFloatTimeDomainData(this.samples);
    m.heard.add(power(this.samples), d.audio.volume);
    const s = m.heard.seconds;
    if (s < 4 || s - m.saved < 2) return;
    m.saved = s;
    const gain = m.heard.gain();
    if (gain === null) return;
    if (this.fx.replayGain !== 'off') {
      const to = replayGainFactor({ track_gain: gain }, this.fx.replayGain, this.fx.rgPreamp);
      const most = replayGainFactor({}, this.fx.replayGain, this.fx.rgPreamp);
      d.rg.gain.setTargetAtTime(Math.min(to, most), this.ctx!.currentTime, 2.5);
    }
    // Half a song (or two minutes) says enough about all of it.
    // Timers run slowly while the window is hidden, so near the end less will do.
    const length = this.duration || t.duration || 240;
    if (s >= Math.min(120, length / 2) || (s > 15 && this.position > length * 0.85))
      measured.set(t.id, gain);
  }

  setReplayGain(mode: AudioSettings['replayGain'], preamp = this.fx.rgPreamp) {
    this.fx.replayGain = mode;
    this.fx.rgPreamp = preamp;
    this.applyReplayGain(this.decks[this.active], this.current);
    this.saveFx();
  }

  setCrossfade(seconds: number) {
    this.fx.crossfade = Math.max(0, Math.min(12, seconds));
    this.saveFx();
  }

  setGapless(on: boolean) {
    this.fx.gapless = on;
    this.saveFx();
  }

  setSpeed(rate: number) {
    this.fx.speed = Math.max(0.5, Math.min(2, Math.round(rate * 100) / 100));
    for (const d of this.decks) d.audio.playbackRate = this.fx.speed;
    this.saveFx();
  }

  setAutoDj(on: boolean) {
    this.fx.autoDj = on;
    this.saveFx();
  }

  setVibe(on: boolean) {
    this.fx.vibe = on;
    this.saveFx();
    this.follow();
  }

  /** The song that was picked on its own; songs with its vibe follow. Null while a
   *  playlist, an album or another list plays. */
  alone = $state<Track | null>(null);
  /** Songs Melody added itself. What the user queues goes before them. */
  private added = new Set<string>();
  /** Artists whose songs were skipped right away since `alone` was picked. */
  private skipped: string[] = [];

  /** Whether more songs should come once the queue runs out. */
  private get endless() {
    return this.repeat !== 'one' && (this.alone ? this.fx.vibe : this.fx.autoDj);
  }

  /** Keeps a few songs coming after one that was picked on its own. */
  private follow() {
    if (this.alone && this.endless && this.queue.length - this.index <= 3) this.refill();
  }

  private filling: { for: Track | null; done: Promise<boolean> } | null = null;
  /** Appends songs like the current one; resolves true if any were added. */
  private refill(): Promise<boolean> {
    const seed = this.current;
    if (!seed || isLive(seed)) return Promise.resolve(false);
    const alone = this.alone;
    if (this.filling?.for === alone && this.filling) return this.filling.done;
    const mine = { for: alone, done: this.findMore(seed, alone) };
    this.filling = mine;
    mine.done.finally(() => {
      if (this.filling === mine) this.filling = null;
    });
    return mine.done;
  }

  private async findMore(seed: Track, alone: Track | null): Promise<boolean> {
    try {
      const more = await api.autoDj({
        seed: $state.snapshot(seed) as Track,
        anchor: $state.snapshot(alone) as Track | null,
        queue: $state.snapshot(this.queue.slice(-200)) as Track[],
        skipped: this.skipped,
      });
      // Something else may have been picked in the meantime.
      if (this.alone !== alone || !this.queue.some((t) => t.id === seed.id)) return false;
      const have = new Set(this.queue.map((t) => t.id));
      const fresh = more.filter((t) => !have.has(t.id));
      if (!fresh.length) return false;
      for (const t of fresh) this.added.add(t.id);
      this.queue.push(...fresh);
      this.save();
      return true;
    } catch {
      return false;
    }
  }

  setVisualizer(mode: AudioSettings['visualizer']) {
    this.fx.visualizer = mode;
    this.saveFx();
  }

  /** First press sets A, second sets B, third clears the loop. */
  cycleLoop() {
    if (this.usingVideo) return;
    const now = this.audio.currentTime;
    if (this.loopA === null) this.loopA = now;
    else if (this.loopB === null && now > this.loopA + 0.5) this.loopB = now;
    else this.clearLoop();
  }

  clearLoop() {
    this.loopA = null;
    this.loopB = null;
  }

  /** Stops playback after `minutes`, or at the end of the song when minutes is "track". */
  setSleep(minutes: number | 'track' | null) {
    this.sleepFactor = 1;
    this.applyVolume();
    this.sleepEndOfTrack = minutes === 'track';
    this.sleepAt = typeof minutes === 'number' ? Date.now() + minutes * 60000 : null;
  }

  private sleepNow() {
    this.setSleep(null);
    this.pause();
  }

  // ---------- transitions ----------

  private nextIndex(): number {
    if (this.repeat === 'one') return -1;
    if (this.index < this.queue.length - 1) return this.index + 1;
    return this.repeat === 'all' && this.queue.length ? 0 : -1;
  }

  /** Runs ten times a second: A-B loop, sleep timer, preloading and crossfades. */
  private tick() {
    const a = this.audio;
    if (this.sleepAt !== null) {
      const left = this.sleepAt - Date.now();
      if (left <= 0) this.sleepNow();
      else if (left < 10000 && this.playing) {
        // Fade out over the last ten seconds.
        this.sleepFactor = left / 10000;
        this.applyVolume();
      }
    }
    if (!this.playing || a.paused || this.usingVideo) return;
    if (this.current && !isLive(this.current)) this.measure(this.current);
    if (this.loopA !== null && this.loopB !== null && a.currentTime >= this.loopB) {
      a.currentTime = this.loopA;
      return;
    }
    const t = this.current;
    if (!t || isLive(t) || this.sleepEndOfTrack || this.loopB !== null) return;
    const d = a.duration;
    if (!isFinite(d) || d <= 0) return;
    const ni = this.nextIndex();
    if (ni < 0) {
      // Top the queue up shortly before the last song ends.
      if (this.endless && this.repeat === 'off' && d - a.currentTime < 30) this.refill();
      return;
    }
    const lead = transitionLead(this.fx, !!this.ctx);
    if (lead < 0) return;
    const left = (d - a.currentTime) / (a.playbackRate || 1);
    const next = this.queue[ni];
    if (left <= lead + 15 && this.preloadedId !== next.id && !isLive(next)) {
      this.preloadedId = next.id;
      const idle = this.idle;
      if (this.fadeTimer) this.finishFade();
      idle.audio.src = streamUrl(next);
      idle.audio.load();
    }
    if (left <= lead && this.preloadedId === next.id) this.advance(ni, lead > 0.5 ? lead : 0);
  }

  /** Switches to the preloaded deck, fading the old one out over `fade` seconds. */
  private advance(ni: number, fade: number) {
    const old = this.decks[this.active];
    this.active = 1 - this.active;
    const now = this.decks[this.active];
    this.index = ni;
    this.preloadedId = null;
    this.counted = false;
    this.error = null;
    this.clearLoop();
    const t = this.current!;
    this.loadedId = t.id;
    this.turn++;
    this.tries = 0;
    this.lastWhy = '';
    this.follow();
    this.duration = t.duration;
    this.position = 0;
    now.audio.playbackRate = this.fx.speed;
    this.applyReplayGain(now, t);
    this.applyVolume();
    const ctxTime = this.ctx?.currentTime ?? 0;
    if (fade > 0 && now.fade && old.fade) {
      now.fade.gain.cancelScheduledValues(ctxTime);
      now.fade.gain.setValueAtTime(0, ctxTime);
      now.fade.gain.linearRampToValueAtTime(1, ctxTime + fade);
      old.fade.gain.cancelScheduledValues(ctxTime);
      old.fade.gain.setValueAtTime(old.fade.gain.value, ctxTime);
      old.fade.gain.linearRampToValueAtTime(0, ctxTime + fade);
      this.fadeTimer = setTimeout(() => this.finishFade(), fade * 1000 + 150);
    } else if (now.fade) {
      now.fade.gain.cancelScheduledValues(ctxTime);
      now.fade.gain.value = 1;
    }
    // Gapless: the old deck plays its last fraction of a second and stops by itself.
    now.audio.play().catch(() => {
      // It failed while it was only being prepared, when nobody was listening for it.
      if (now.audio.error && now === this.decks[this.active]) this.onFailed();
    });
    this.announce(t);
    this.playing = true;
    this.updateMediaSession();
    this.save();
  }

  /** Ends a crossfade: silences and resets the deck that faded out. */
  private finishFade() {
    if (this.fadeTimer) clearTimeout(this.fadeTimer);
    this.fadeTimer = null;
    const old = this.idle;
    old.audio.pause();
    if (old.fade && this.ctx) {
      old.fade.gain.cancelScheduledValues(this.ctx.currentTime);
      old.fade.gain.value = 1;
    }
  }

  /** Stops whatever the idle deck is doing (a fade-out or a preload). */
  private resetIdle() {
    this.finishFade();
    if (this.preloadedId) {
      this.idle.audio.removeAttribute('src');
      this.idle.audio.load();
      this.preloadedId = null;
    }
  }

  // ---------- loading ----------

  private load(autoplay: boolean, startAt = 0) {
    const t = this.current;
    this.resetIdle();
    this.clearLoop();
    const deck = this.decks[this.active];
    if (deck.fade && this.ctx) {
      deck.fade.gain.cancelScheduledValues(this.ctx.currentTime);
      deck.fade.gain.value = 1;
    }
    if (!t) {
      if (this.videoOn) {
        this.videoOn = false;
        this.video?.stop();
      }
      this.audio.removeAttribute('src');
      this.audio.load();
      this.loadedId = null;
      return;
    }
    this.counted = false;
    this.error = null;
    this.wanted = autoplay;
    this.turn++;
    if (this.loadedId !== t.id) {
      this.tries = 0;
      this.lastWhy = '';
    }
    this.loadedId = t.id;
    if (autoplay) this.follow();
    if (isVideo(t) && this.video) {
      this.audio.pause();
      this.audio.removeAttribute('src');
      this.audio.load();
      this.videoOn = true;
      this.duration = t.duration;
      this.position = startAt;
      this.playing = false;
      this.buffering = autoplay;
      this.video.load($state.snapshot(t) as Track, autoplay, startAt);
      this.applyVolume();
      if (autoplay) this.announce(t);
      this.updateMediaSession();
      this.save();
      return;
    }
    if (this.videoOn) {
      this.videoOn = false;
      this.video?.stop();
    }
    if (startAt === 0 && t.source === 'podcast') startAt = this.podcastPosition(t.id);
    this.duration = t.duration;
    this.position = startAt;
    this.audio.src = streamUrl(t);
    this.audio.playbackRate = this.fx.speed;
    this.applyReplayGain(deck, t);
    if (startAt > 0) {
      const seekOnce = () => {
        this.audio.currentTime = startAt;
        this.audio.removeEventListener('loadedmetadata', seekOnce);
      };
      this.audio.addEventListener('loadedmetadata', seekOnce);
    }
    if (autoplay) {
      this.play();
      this.announce(t);
    }
    this.updateMediaSession();
    this.save();
  }

  // ---------- transport ----------

  async play() {
    if (!this.current) return;
    this.wanted = true;
    // Pressing play on a song that failed tries it again.
    if (this.loadedId !== this.current.id || (this.audio.error && !this.usingVideo))
      return this.load(true, this.position);
    if (this.usingVideo) return this.video!.play();
    this.ensureGraph();
    try {
      await this.audio.play();
    } catch (e) {
      const err = e as Error;
      // A song that can't load is reported by the audio element's error event, which
      // also asks yt-dlp for the reason; the browser's own wording says nothing useful.
      if (err.name !== 'AbortError' && err.name !== 'NotSupportedError')
        this.error = String(err.message ?? e);
    }
  }

  pause() {
    this.wanted = false;
    if (this.usingVideo) this.video!.pause();
    else this.audio.pause();
  }

  toggle() {
    // While a song is still loading or being tried again, this stops it too.
    if (this.playing || (this.wanted && this.buffering)) this.pause();
    else this.play();
  }

  seek(t: number) {
    if (!this.current) return;
    const d = this.duration || this.current.duration;
    const to = Math.max(0, Math.min(t, d ? d - 0.25 : t));
    if (this.usingVideo) {
      this.video!.seek(to);
      this.position = to;
      return;
    }
    this.audio.currentTime = to;
    this.position = this.audio.currentTime;
  }

  skip(delta: number) {
    this.seek(this.pos + delta);
  }

  next(auto = false) {
    if (!this.queue.length) return;
    const from = this.current;
    if (!auto && this.alone && from && this.pos < 30 && this.added.has(from.id))
      this.skipped = [...this.skipped, from.artist].slice(-10);
    if (this.index < this.queue.length - 1) this.index++;
    else if (this.repeat === 'all') this.index = 0;
    else {
      if (this.endless && (auto || this.alone)) {
        this.refill().then((added) => {
          // The user may have moved on while songs were looked up.
          if (this.current !== from) return;
          if (added) this.next(true);
          else if (auto) {
            this.pause();
            this.seek(0);
          }
        });
      } else if (auto) {
        this.pause();
        this.seek(0);
      }
      return;
    }
    this.load(true);
  }

  prev() {
    if (this.pos > 3 || this.index <= 0) {
      if (this.index <= 0 && this.repeat === 'all' && this.pos <= 3) {
        this.index = this.queue.length - 1;
        return this.load(true);
      }
      return this.seek(0);
    }
    this.index--;
    this.load(true);
  }

  jumpTo(i: number) {
    if (i < 0 || i >= this.queue.length) return;
    this.index = i;
    this.load(true);
  }

  private volumeSave: ReturnType<typeof setTimeout> | undefined;

  setVolume(v: number) {
    this.volume = Math.max(0, Math.min(1, v));
    this.muted = false;
    this.applyVolume();
    clearTimeout(this.volumeSave);
    this.volumeSave = setTimeout(() => this.save(), 300);
  }

  toggleMute() {
    this.muted = !this.muted;
    this.applyVolume();
  }

  private applyVolume() {
    // A perceptual curve feels more natural than linear volume.
    const v = this.muted ? 0 : this.volume ** 2 * this.sleepFactor;
    for (const d of this.decks) d.audio.volume = v;
    this.video?.setVolume(this.muted ? 0 : this.volume * this.sleepFactor);
  }

  cycleRepeat() {
    this.repeat = this.repeat === 'off' ? 'all' : this.repeat === 'all' ? 'one' : 'off';
    this.save();
  }

  toggleShuffle() {
    const cur = this.current;
    if (!this.shuffle) {
      this.unshuffled = this.queue.slice();
      const rest = this.queue.filter((_, i) => i !== this.index);
      this.queue = cur ? [cur, ...shuffled(rest)] : shuffled(rest);
      this.index = cur ? 0 : -1;
    } else if (this.unshuffled) {
      // Keep tracks added while shuffled, in their order, after the original ones.
      const ids = new Set(this.queue.map((t) => t.id));
      const base = this.unshuffled.filter((t) => ids.has(t.id));
      const baseIds = new Set(base.map((t) => t.id));
      this.queue = [...base, ...this.queue.filter((t) => !baseIds.has(t.id))];
      this.index = cur ? this.queue.findIndex((t) => t.id === cur.id) : -1;
      this.unshuffled = null;
    }
    this.shuffle = !this.shuffle;
    this.save();
  }

  // ---------- queue ----------

  video: VideoEngine | null = null;
  private videoOn = false;

  /** True while the current song plays in the video player instead of the audio decks. */
  private get usingVideo() {
    return this.videoOn && isVideo(this.current);
  }

  /** Where playback is now, whichever engine plays. */
  private get pos() {
    return this.usingVideo ? this.position : this.audio.currentTime;
  }

  /** Events from the video player. */
  videoEvent(type: string, data: { time?: number; duration?: number } = {}) {
    if (!this.usingVideo) return;
    if (type === 'play') {
      this.playing = true;
      this.buffering = false;
      this.error = null;
    } else if (type === 'pause') {
      this.playing = false;
      this.save();
    } else if (type === 'buffering') this.buffering = true;
    else if (type === 'time') {
      if (data.duration) this.duration = data.duration;
      this.onTime(data.time ?? 0);
    } else if (type === 'ended') {
      this.playing = false;
      this.onEnded();
    }
  }

  /** The video player couldn't play the song; skip it after a moment. */
  videoError(message: string, skip: boolean) {
    if (!this.usingVideo) return;
    this.error = message;
    this.playing = false;
    this.buffering = false;
    if (skip && this.hasNext) setTimeout(() => this.next(true), 1500);
  }

  /** Plays songs that can't go through Melody's own audio (YouTube, Spotify); set by
   *  extras.  Returns true when it took the songs. */
  external: ((tracks: Track[], start: number) => boolean) | null = null;

  /** Takes songs for another device while the controls act on that one; set by sync. */
  elsewhere: {
    play: (tracks: Track[], start: number, alone?: boolean) => boolean;
    add: (tracks: Track[], next: boolean) => boolean;
    key: (k: string) => boolean;
  } | null = null;

  playTracks(tracks: Track[], start = 0) {
    if (!tracks.length) return;
    if (isExternal(tracks[start]) && this.external?.(tracks, start)) return;
    if (this.elsewhere?.play(tracks, start)) return;
    this.playHere(tracks, start);
  }

  /** Plays a song picked on its own from `list` (search results, for example): songs with
   *  the same vibe follow, not the rest of the list. */
  playSong(list: Track[], i: number) {
    const t = list[i];
    if (!t) return;
    if (!this.fx.vibe || isLive(t) || isExternal(t) || t.source === 'podcast')
      return this.playTracks(list, i);
    if (this.elsewhere?.play([t], 0, true)) return;
    this.playHere([t], 0, true);
  }

  /** Plays on this device, whatever the controls act on. */
  playHere(tracks: Track[], start = 0, alone = false) {
    if (!tracks.length) return;
    this.alone = null;
    this.added.clear();
    this.skipped = [];
    if (tracks.some(isExternal)) {
      const keep = tracks[start];
      tracks = tracks.filter((t) => !isExternal(t));
      start = Math.max(0, tracks.indexOf(keep));
      if (!tracks.length) return;
    }
    this.unshuffled = null;
    if (this.shuffle) {
      const first = tracks[start];
      this.unshuffled = tracks.slice();
      this.queue = [first, ...shuffled(tracks.filter((_, i) => i !== start))];
      this.index = 0;
    } else {
      this.queue = tracks.slice();
      this.index = start;
    }
    if (alone) this.alone = this.current;
    this.load(true);
  }

  playNext(tracks: Track[]) {
    if (!this.elsewhere?.add(tracks, true)) this.addHere(tracks, true);
  }

  addToQueue(tracks: Track[]) {
    if (!this.elsewhere?.add(tracks, false)) this.addHere(tracks, false);
  }

  /** Queues songs on this device: right after the playing one, or at the end. */
  addHere(tracks: Track[], next: boolean) {
    tracks = tracks.filter((t) => !isExternal(t));
    if (!tracks.length) return;
    if (!this.queue.length) return this.playHere(tracks);
    let at = next ? this.index + 1 : this.queue.length;
    // Before the songs Melody added itself.
    if (!next) while (at > this.index + 1 && this.added.has(this.queue[at - 1].id)) at--;
    this.queue.splice(at, 0, ...tracks);
    this.save();
  }

  removeAt(i: number) {
    if (i === this.index) {
      this.queue.splice(i, 1);
      if (this.index >= this.queue.length) this.index = this.queue.length - 1;
      this.load(this.playing);
      return;
    }
    this.queue.splice(i, 1);
    if (i < this.index) this.index--;
    this.save();
  }

  move(from: number, to: number) {
    if (from === to) return;
    const [t] = this.queue.splice(from, 1);
    this.queue.splice(to, 0, t);
    if (this.index === from) this.index = to;
    else if (from < this.index && to >= this.index) this.index--;
    else if (from > this.index && to <= this.index) this.index++;
    this.save();
  }

  clearUpcoming(): Track[] {
    const gone = this.queue.splice(this.index + 1);
    this.save();
    return gone;
  }

  /** Takes "Clear upcoming" back. Songs queued since then come after. */
  restoreUpcoming(tracks: Track[]) {
    this.queue.splice(this.index + 1, 0, ...tracks);
    this.save();
  }

  /** Keeps queued tracks in sync after a library change (e.g. favourite toggled). */
  patchTrack(id: string, patch: Partial<Track>) {
    for (const t of this.queue) if (t.id === id) Object.assign(t, patch);
  }

  // ---------- events ----------

  private onTime(at = this.audio.currentTime) {
    this.position = at;
    const t = this.current;
    if (t && !this.counted) {
      const d = isFinite(this.duration) ? this.duration || t.duration : 0;
      // Same rule scrobblers use: half the track or four minutes, whichever comes first.
      const threshold = isLive(t) ? 30 : d > 0 ? Math.min(d / 2, 240) : Infinity;
      if (this.position >= threshold) {
        this.counted = true;
        api.recordPlay($state.snapshot(t) as Track).catch(() => {});
      }
    }
    if (t?.source === 'podcast') this.savePodcastPosition(t.id, this.position, this.duration);
    if ('mediaSession' in navigator && this.duration > 0 && isFinite(this.duration)) {
      try {
        navigator.mediaSession.setPositionState({
          duration: this.duration,
          position: Math.min(this.position, this.duration),
          playbackRate: this.usingVideo ? 1 : this.audio.playbackRate,
        });
      } catch {
        /* not supported */
      }
    }
    this.saveSoon();
  }

  private onEnded() {
    if (this.current?.source === 'podcast') this.savePodcastPosition(this.current.id, 0, 0);
    if (this.sleepEndOfTrack) {
      this.setSleep(null);
      this.seek(0);
      return;
    }
    if (this.repeat === 'one') {
      this.seek(0);
      this.counted = false;
      this.play();
    } else {
      this.next(true);
    }
  }

  /** Tells scrobbling services what's playing now. */
  private announce(t: Track) {
    api.nowPlaying($state.snapshot(t) as Track).catch(() => {});
  }

  // ---------- OS media controls ----------

  private setupMediaSession() {
    if (!('mediaSession' in navigator)) return;
    const ms = navigator.mediaSession;
    const set = (a: MediaSessionAction, h: MediaSessionActionHandler) => {
      try {
        ms.setActionHandler(a, h);
      } catch {
        /* unsupported action */
      }
    };
    set('play', () => this.play());
    set('pause', () => this.pause());
    set('nexttrack', () => this.next());
    set('previoustrack', () => this.prev());
    set('seekto', (d) => d.seekTime !== undefined && this.seek(d.seekTime));
    set('seekforward', () => this.skip(10));
    set('seekbackward', () => this.skip(-10));
  }

  private updateMediaSession() {
    if (!('mediaSession' in navigator) || !this.current) return;
    const t = this.current;
    const art = artUrl(t.art);
    navigator.mediaSession.metadata = new MediaMetadata({
      title: t.title,
      artist: t.artist,
      album: t.album,
      artwork: art ? [{ src: art, sizes: '512x512' }] : [],
    });
  }

  // ---------- podcast resume ----------

  private podcastPositions(): Record<string, number> {
    try {
      return JSON.parse(localStorage.getItem('melody.podcastPositions') ?? '{}');
    } catch {
      return {};
    }
  }

  /** Where the user stopped in an episode (0 if new or finished). */
  podcastPosition(id: string): number {
    return this.podcastPositions()[id] ?? 0;
  }

  private lastPodcastSave = 0;
  private savePodcastPosition(id: string, pos: number, dur: number) {
    if (pos !== 0 && Date.now() - this.lastPodcastSave < 5000) return;
    this.lastPodcastSave = Date.now();
    const all = this.podcastPositions();
    // Treat the last minute as finished.
    if (pos < 15 || (dur > 0 && pos > dur - 60)) delete all[id];
    else all[id] = Math.floor(pos);
    localStorage.setItem('melody.podcastPositions', JSON.stringify(all));
  }

  // ---------- persistence ----------

  private saveSoon() {
    if (this.saveTimer) return;
    this.saveTimer = setTimeout(() => {
      this.saveTimer = null;
      this.savePlace();
    }, 5000);
  }

  private savePlace() {
    try {
      localStorage.setItem(
        PLACE_KEY,
        JSON.stringify({ id: this.current?.id ?? null, position: this.pos }),
      );
    } catch {
      /* storage full or unavailable */
    }
  }

  private save() {
    try {
      const from = Math.max(0, this.index - SAVED_BEFORE);
      localStorage.setItem(
        STORAGE_KEY,
        JSON.stringify({
          queue: $state.snapshot(this.queue.slice(from, from + SAVED_QUEUE)),
          index: this.index - from,
          volume: this.volume,
          shuffle: this.shuffle,
          repeat: this.repeat,
          alone: $state.snapshot(this.alone),
          added: this.alone ? [...this.added] : [],
        }),
      );
    } catch {
      /* storage full or unavailable */
    }
    this.savePlace();
  }

  private restore() {
    try {
      const s = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? 'null');
      if (!s) return this.applyVolume();
      this.queue = Array.isArray(s.queue) ? s.queue : [];
      this.index = Math.min(s.index ?? -1, this.queue.length - 1);
      this.volume = typeof s.volume === 'number' ? s.volume : 0.8;
      this.shuffle = !!s.shuffle;
      this.repeat = ['off', 'all', 'one'].includes(s.repeat) ? s.repeat : 'off';
      this.alone = s.alone ?? null;
      this.added = new Set(Array.isArray(s.added) ? s.added : []);
      this.applyVolume();
      const place = JSON.parse(localStorage.getItem(PLACE_KEY) ?? 'null');
      const at = place?.id === this.current?.id ? place?.position : s.position;
      if (this.current) this.load(false, at ?? 0);
    } catch {
      this.applyVolume();
    }
  }
}

export const player = new Player();
