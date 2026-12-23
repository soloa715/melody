// Lyrics written by listening to the song: a speech model on this computer, either one
// Melody downloads and runs or one in the user's Ollama. The audio is decoded here, by
// the same engine that plays it, and handed to the backend as plain samples.

import {
  api,
  onEvent,
  streamUrl,
  type FoundLyrics,
  type OllamaModel,
  type SpeechGpu,
  type SpeechModel,
  type Track,
} from './api';
import { settings, toast } from './state.svelte';

const RATE = 16000;
/** Mixes and audiobooks would take very long. */
const LONGEST = 20 * 60;

/** Decodes a song to 16 kHz mono samples, which is what speech models listen to. */
async function samplesOf(track: Track, signal: AbortSignal): Promise<Float32Array<ArrayBuffer>> {
  const r = await fetch(streamUrl(track), { signal });
  if (!r.ok) throw (await r.text()) || "This song's audio couldn't be read";
  const audio = await new OfflineAudioContext(1, 1, RATE).decodeAudioData(await r.arrayBuffer());
  if (audio.duration > LONGEST) throw 'Songs over 20 minutes are too long for this';
  const out = new Float32Array(audio.length);
  for (let c = 0; c < audio.numberOfChannels; c++) {
    const data = audio.getChannelData(c);
    for (let i = 0; i < out.length; i++) out[i] += data[i] / audio.numberOfChannels;
  }
  return out;
}

class Speech {
  /** Models Melody can run itself; empty on phones. */
  models = $state<SpeechModel[]>([]);
  /** Null until looked up. */
  gpu = $state<SpeechGpu | null>(null);
  ollama = $state<OllamaModel[]>([]);
  ollamaError = $state('');
  looking = $state(false);
  /** The model being downloaded and how far it is. */
  download = $state<{ id: string; percent: number } | null>(null);
  /** The song being listened to. */
  job = $state<{
    id: string;
    title: string;
    /** Listening to time the lyrics there are, not to write new ones. */
    timing: boolean;
    reading: boolean;
    percent: number;
  } | null>(null);
  private stopper = new AbortController();
  /** The last job's number: the time, so it also counts up after a restart of the page. */
  private number = 0;

  /** Everything is set up, so lyrics can be written. */
  ready = $derived(
    settings.speech === 'ollama'
      ? !!settings.ollamaModel
      : settings.speech === 'melody' &&
          this.models.some((m) => m.id === settings.speechModel && m.ready),
  );

  async refresh() {
    this.models = await api.speechModels().catch(() => []);
  }

  /** Looks for a graphics card; `again` after Melody crashed with it. */
  async findGpu(again = false) {
    this.gpu = await api.speechGpu(again).catch(() => null);
  }

  async findOllama() {
    this.looking = true;
    this.ollamaError = '';
    try {
      this.ollama = await api.ollamaModels(settings.ollamaAddress);
      if (!this.ollama.some((m) => m.name === settings.ollamaModel))
        settings.ollamaModel = this.ollama.find((m) => m.audio)?.name ?? '';
    } catch (e) {
      this.ollama = [];
      this.ollamaError = String(e);
    } finally {
      this.looking = false;
    }
  }

  async get(id: string) {
    if (this.download) return;
    this.download = { id, percent: 0 };
    try {
      await api.speechDownload(id);
      settings.speechModel = id;
      toast('The speech model is ready');
    } catch (e) {
      if (!String(e).includes('cancelled')) toast(String(e), 'error');
    } finally {
      this.download = null;
      await this.refresh();
    }
  }

  stopDownload() {
    api.speechStopDownload();
  }

  async remove(id: string) {
    try {
      await api.speechDelete(id);
    } catch (e) {
      toast(String(e), 'error');
    }
    await this.refresh();
    if (settings.speechModel === id)
      settings.speechModel = this.models.find((m) => m.ready)?.id ?? '';
  }

  /** Writes a song's lyrics. Null when it was stopped, or when `auto` can't start now. */
  make(track: Track, auto: boolean): Promise<FoundLyrics | null> {
    return this.listen(track, auto, false, settings.speechLanguage);
  }

  /** Writes down when each word is sung, without saving it, to time the lyrics there are. */
  hear(track: Track, auto: boolean, language: string): Promise<FoundLyrics | null> {
    return this.listen(track, auto, true, settings.speechLanguage || language);
  }

  private async listen(
    track: Track,
    auto: boolean,
    timing: boolean,
    language: string,
  ): Promise<FoundLyrics | null> {
    if (settings.speech === 'off') return null;
    if (this.job) {
      if (auto) return null;
      throw 'Melody is still listening to another song';
    }
    if (auto && track.duration > LONGEST) return null;
    const number = (this.number = Math.max(this.number + 1, Date.now()));
    const { signal } = (this.stopper = new AbortController());
    // Stopping frees the screen at once; the model ends its step in the background.
    const stopped = new Promise<null>((done) => signal.addEventListener('abort', () => done(null)));
    this.job = { id: track.id, title: track.title, timing, reading: true, percent: 0 };
    const work = async () => {
      const samples = await samplesOf(track, signal);
      if (signal.aborted) return null;
      if (this.job) this.job.reading = false;
      return api.makeLyrics(samples.buffer, {
        track: track.id,
        engine: settings.speech === 'ollama' ? 'ollama' : 'melody',
        model: settings.speech === 'ollama' ? settings.ollamaModel : settings.speechModel,
        address: settings.ollamaAddress,
        language,
        gpu: settings.speechGpu,
        draft: timing,
        number,
      });
    };
    try {
      return await Promise.race([work(), stopped]);
    } finally {
      // After a stop, another song may already be on.
      if (this.number === number) this.job = null;
    }
  }

  stop() {
    this.stopper.abort();
    api.stopLyrics(this.number);
  }
}

export const speech = new Speech();
speech.refresh();

onEvent<number>('speech-download', (p) => {
  if (speech.download) speech.download.percent = p;
});
onEvent<number>('speech-progress', (p) => {
  if (speech.job) speech.job.percent = p;
});
