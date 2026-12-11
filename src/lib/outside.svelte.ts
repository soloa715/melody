// Music that plays through an official outside player instead of Melody's own audio:
// YouTube and SoundCloud in their embedded players (a visible window, as their rules
// require), and Spotify through the Spotify app, which Melody remote-controls.

import { api, isTauri, type SpotifyDevice, type SpotifyState, type Track } from './api';
import { untrack } from 'svelte';
import { player } from './player.svelte';
import { toast } from './state.svelte';

// ---------- embedded players (YouTube, SoundCloud) ----------

class Embed {
  kind = $state<'yt' | 'sc' | null>(null);
  list = $state<Track[]>([]);
  index = $state(0);
  /** SoundCloud link being played. */
  url = $state('');
  playing = $state(false);
  time = $state(0);
  duration = $state(0);
  error = $state<string | null>(null);
  big = $state(false);
  frame: HTMLIFrameElement | null = null;

  current = $derived(this.kind === 'yt' ? (this.list[this.index] ?? null) : null);

  /** The page shown in the iframe. Recreated only when the kind changes. */
  src = $state('');

  playYouTube(list: Track[], index: number) {
    const yt = list.filter((t) => t.source === 'youtube');
    const start = Math.max(0, yt.indexOf(list[index]));
    if (!yt.length) return;
    this.list = yt;
    this.index = start;
    this.error = null;
    this.open('yt', `kind=yt&v=${encodeURIComponent(videoId(yt[start]))}`, () =>
      this.send('load', videoId(yt[start])),
    );
  }

  playSoundCloud(url: string) {
    this.url = url;
    this.list = [];
    this.error = null;
    this.open('sc', `kind=sc&url=${encodeURIComponent(url)}`, () => this.send('load', url));
  }

  private open(kind: 'yt' | 'sc', query: string, reuse: () => void) {
    player.pause();
    if (this.kind === kind && this.src && isTauri) {
      reuse();
    } else {
      this.kind = kind;
      this.src = isTauri ? api.embedUrl(query) : demoUrl(kind, query);
    }
    this.time = 0;
    this.duration = 0;
  }

  send(cmd: string, arg?: unknown) {
    this.frame?.contentWindow?.postMessage({ src: 'melody-app', cmd, arg }, '*');
  }

  toggle() {
    this.send(this.playing ? 'pause' : 'play');
  }

  next() {
    if (this.kind !== 'yt' || this.index >= this.list.length - 1) return;
    this.index++;
    this.send('load', videoId(this.list[this.index]));
  }

  prev() {
    if (this.kind !== 'yt' || this.index === 0) return;
    this.index--;
    this.send('load', videoId(this.list[this.index]));
  }

  close() {
    this.kind = null;
    this.src = '';
    this.playing = false;
    this.list = [];
  }

  onMessage(m: { type: string; time?: number; duration?: number; code?: unknown }) {
    if (m.type === 'play') {
      this.playing = true;
      this.error = null;
      player.pause();
    } else if (m.type === 'pause') this.playing = false;
    else if (m.type === 'ended') {
      this.playing = false;
      this.next();
    } else if (m.type === 'time') {
      this.time = m.time ?? 0;
      this.duration = m.duration ?? 0;
    } else if (m.type === 'error') {
      this.error = embedError(m.code);
      // Skip videos whose owners don't allow embedding.
      if ((m.code === 101 || m.code === 150) && this.index < this.list.length - 1) {
        toast(`Skipped "${this.current?.title}": its owner doesn't allow playing it in apps`);
        this.next();
      }
    }
  }
}

function embedError(code: unknown) {
  if (code === 101 || code === 150)
    return "The video's owner (often the record label) only allows it on YouTube itself.";
  if (code === 100) return 'This video was removed or is private.';
  if (code === 153) return 'YouTube refused the player. Try again, or open it on YouTube.';
  if (code === 'offline') return "Couldn't reach the service. Check your internet connection.";
  return 'This song could not be played.';
}

export const videoId = (t: Track) => t.uri.replace(/^youtube:/, '');

function demoUrl(kind: 'yt' | 'sc', query: string) {
  const q = new URLSearchParams(query);
  return kind === 'yt'
    ? `https://www.youtube-nocookie.com/embed/${q.get('v')}?autoplay=1`
    : `https://w.soundcloud.com/player/?visual=true&url=${encodeURIComponent(q.get('url') ?? '')}`;
}

export const embed = new Embed();

if (typeof window !== 'undefined') {
  window.addEventListener('message', (e) => {
    const m = e.data;
    if (!m || m.src !== 'melody-embed') return;
    if (e.source !== embed.frame?.contentWindow) return;
    embed.onMessage(m);
  });
}

// When Melody's own player starts, pause the outside players.
$effect.root(() => {
  $effect(() => {
    if (!player.playing) return;
    untrack(() => {
      if (embed.playing) embed.send('pause');
      if (spotify.state?.playing) spotify.cmd('pause');
    });
  });
});

// ---------- Spotify remote ----------

class SpotifyRemote {
  state = $state<SpotifyState | null>(null);
  devices = $state<SpotifyDevice[]>([]);
  device = $state<string>('');
  private timer: ReturnType<typeof setInterval> | null = null;
  private watchers = 0;

  /** Polls the Spotify app's state while a Spotify screen is open. */
  watch() {
    this.watchers++;
    if (!this.timer) {
      this.refresh();
      this.timer = setInterval(() => this.refresh(), 3000);
    }
    return () => {
      this.watchers--;
      if (this.watchers <= 0 && this.timer) {
        clearInterval(this.timer);
        this.timer = null;
      }
    };
  }

  async refresh() {
    try {
      this.state = await api.spotifyState();
    } catch {
      this.state = null;
    }
  }

  async loadDevices() {
    try {
      this.devices = await api.spotifyDevices();
      if (!this.device) this.device = this.devices.find((d) => d.active)?.id ?? '';
    } catch (e) {
      toast(String(e), 'error');
    }
  }

  async play(tracks: Track[], start: number) {
    const list = tracks.filter((t) => t.source === 'spotify');
    const offset = Math.max(0, list.indexOf(tracks[start]));
    try {
      player.pause();
      if (embed.playing) embed.send('pause');
      await api.spotifyPlay(
        list.map((t) => t.uri),
        offset,
        this.device || undefined,
      );
      toast(`Playing "${list[offset].title}" on Spotify`);
      setTimeout(() => this.refresh(), 800);
    } catch (e) {
      toast(String(e), 'error');
    }
  }

  async cmd(cmd: string, value?: number) {
    try {
      await api.spotifyCmd(cmd, value, this.device || undefined);
      setTimeout(() => this.refresh(), 400);
    } catch (e) {
      toast(String(e), 'error');
    }
  }

  async transfer(id: string) {
    this.device = id;
    if (id) await this.cmd('transfer');
  }
}

export const spotify = new SpotifyRemote();

player.external = (tracks, start) => {
  const t = tracks[start];
  if (t.source === 'youtube') {
    embed.playYouTube(tracks, start);
    return true;
  }
  if (t.source === 'spotify') {
    spotify.play(tracks, start);
    return true;
  }
  return false;
};

/** Plays a YouTube or SoundCloud link; returns false for other links. */
export async function playOutsideLink(link: string): Promise<boolean> {
  const url = link.trim();
  if (/^https?:\/\/([a-z0-9-]+\.)?(youtube\.com|youtu\.be|youtube-nocookie\.com)\//i.test(url)) {
    try {
      const t = await api.youtubeLink(url);
      embed.playYouTube([t], 0);
    } catch (e) {
      toast(String(e), 'error');
    }
    return true;
  }
  if (/^https?:\/\/(www\.|m\.|on\.)?soundcloud\.com\//i.test(url)) {
    embed.playSoundCloud(url);
    rememberSoundCloud(url);
    return true;
  }
  return false;
}

// Recently played SoundCloud links, kept on this computer.
const SC_KEY = 'melody.soundcloud';
export const soundcloudLinks = $state<{ list: string[] }>({
  list: (() => {
    try {
      return JSON.parse(localStorage.getItem(SC_KEY) ?? '[]') as string[];
    } catch {
      return [];
    }
  })(),
});

export function rememberSoundCloud(url: string) {
  soundcloudLinks.list = [url, ...soundcloudLinks.list.filter((u) => u !== url)].slice(0, 30);
  localStorage.setItem(SC_KEY, JSON.stringify(soundcloudLinks.list));
}

export function forgetSoundCloud(url: string) {
  soundcloudLinks.list = soundcloudLinks.list.filter((u) => u !== url);
  localStorage.setItem(SC_KEY, JSON.stringify(soundcloudLinks.list));
}
