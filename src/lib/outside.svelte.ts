// Music that plays through an official outside player instead of Melody's own audio:
// YouTube and SoundCloud in their embedded players (a visible window, as their rules
// require), and Spotify through the Spotify app, which Melody remote-controls.

import { api, isTauri, type SpotifyDevice, type SpotifyState, type Track } from './api';
import { untrack } from 'svelte';
import { player, type VideoEngine } from './player.svelte';
import { toast } from './state.svelte';
import { playLink, ytdlp } from './ytdlp.svelte';

// ---------- YouTube: official embedded player, driven by Melody's player ----------

const SIZE_KEY = 'melody.videoSize';

class Video implements VideoEngine {
  track = $state<Track | null>(null);
  /** The page shown in the iframe; set once and reused while it stays open. */
  src = $state('');
  /** Bigger corner tile. */
  large = $state(localStorage.getItem(SIZE_KEY) === 'large');
  /** Placeholder in Now Playing that the video moves over while that screen is open. */
  slot = $state<HTMLElement | null>(null);
  error = $state<string | null>(null);
  frame: HTMLIFrameElement | null = null;
  private ready = false;
  private volume = 0.8;
  private pending: { v: string; start: number; autoplay: boolean } | null = null;

  load(t: Track, autoplay: boolean, startAt: number) {
    soundcloud.close();
    this.track = t;
    this.error = null;
    const v = videoId(t);
    const start = Math.floor(startAt);
    if (this.src && this.ready) {
      this.send('load', { v, start, autoplay });
    } else if (this.src) {
      // The player page is still starting; load once it says it's ready.
      this.pending = { v, start, autoplay };
    } else {
      this.ready = false;
      const q = `kind=yt&v=${encodeURIComponent(v)}&start=${start}&autoplay=${autoplay ? 1 : 0}`;
      this.src = isTauri ? api.embedUrl(q) : `/embed?${q}`;
    }
  }

  play() {
    this.send('play');
  }
  pause() {
    this.send('pause');
  }
  seek(t: number) {
    this.send('seek', t);
  }
  setVolume(v: number) {
    this.volume = v;
    this.send('volume', v);
  }
  stop() {
    this.send('pause');
    this.track = null;
    this.src = '';
    this.ready = false;
    this.pending = null;
  }

  toggleSize() {
    this.large = !this.large;
    localStorage.setItem(SIZE_KEY, this.large ? 'large' : 'small');
  }

  send(cmd: string, arg?: unknown) {
    this.frame?.contentWindow?.postMessage({ src: 'melody-app', cmd, arg }, '*');
  }

  onMessage(m: EmbedMessage) {
    if (m.type === 'ready') {
      this.ready = true;
      this.send('volume', this.volume);
      if (this.pending) this.send('load', this.pending);
      this.pending = null;
    } else if (m.type === 'error') {
      this.error = embedError(m.code);
      player.videoError(this.error, m.code === 101 || m.code === 150 || m.code === 100);
    } else {
      if (m.type === 'play') this.error = null;
      player.videoEvent(m.type, m);
    }
  }
}

// ---------- SoundCloud: official widget, on its own ----------

class SoundCloud {
  url = $state('');
  src = $state('');
  playing = $state(false);
  error = $state<string | null>(null);
  frame: HTMLIFrameElement | null = null;

  play(url: string) {
    player.pause();
    this.url = url;
    this.error = null;
    const q = `kind=sc&url=${encodeURIComponent(url)}`;
    this.src = isTauri ? api.embedUrl(q) : `/embed?${q}`;
  }

  send(cmd: string, arg?: unknown) {
    this.frame?.contentWindow?.postMessage({ src: 'melody-app', cmd, arg }, '*');
  }

  close() {
    if (!this.src) return;
    this.send('pause');
    this.src = '';
    this.url = '';
    this.playing = false;
  }

  onMessage(m: EmbedMessage) {
    if (m.type === 'play') {
      this.playing = true;
      this.error = null;
      player.pause();
    } else if (m.type === 'pause' || m.type === 'ended') this.playing = false;
    else if (m.type === 'error') this.error = embedError(m.code);
  }
}

interface EmbedMessage {
  type: string;
  time?: number;
  duration?: number;
  code?: unknown;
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

export const video = new Video();
export const soundcloud = new SoundCloud();
player.video = video;

if (typeof window !== 'undefined') {
  window.addEventListener('message', (e) => {
    const m = e.data;
    if (!m || m.src !== 'melody-embed') return;
    if (e.source && e.source === video.frame?.contentWindow) video.onMessage(m);
    else if (e.source && e.source === soundcloud.frame?.contentWindow) soundcloud.onMessage(m);
  });
}

// When Melody's player starts, pause SoundCloud and Spotify.
$effect.root(() => {
  $effect(() => {
    if (!player.playing) return;
    untrack(() => {
      if (soundcloud.playing) soundcloud.send('pause');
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
      if (soundcloud.playing) soundcloud.send('pause');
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
  if (t.source === 'spotify') {
    spotify.play(tracks, start);
    return true;
  }
  return false;
};

/** Plays a YouTube or SoundCloud link; returns false for other links. With yt-dlp
 * installed, links play in Melody's own player instead of the sites' embedded ones. */
export async function playOutsideLink(link: string): Promise<boolean> {
  const url = link.trim();
  if (ytdlp.ready && /^https?:\/\//i.test(url)) {
    if (/soundcloud\.com\//i.test(url)) rememberSoundCloud(url);
    return playLink(url);
  }
  if (/^https?:\/\/([a-z0-9-]+\.)?(youtube\.com|youtu\.be|youtube-nocookie\.com)\//i.test(url)) {
    try {
      const t = await api.youtubeLink(url);
      player.playTracks([t], 0);
    } catch (e) {
      toast(String(e), 'error');
    }
    return true;
  }
  if (/^https?:\/\/(www\.|m\.|on\.)?soundcloud\.com\//i.test(url)) {
    soundcloud.play(url);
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
