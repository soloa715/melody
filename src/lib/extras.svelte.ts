// Web remote, mini player and album-art theme: small features that tie the player,
// the window and the backend together.

import { api, artUrl, isLive, isPhone, isTauri, type DiscordPresence, type Track } from './api';
import { accentFromImage } from './artColor';
import { deck } from './deck.svelte';
import { isVideo, player } from './player.svelte';
import { nav, settings, toast } from './state.svelte';

// ---------- web remote ----------

class RemoteControl {
  url = $state<string | null>(null);
  private timer: ReturnType<typeof setInterval> | null = null;

  async init() {
    this.url = await api.remoteStatus().catch(() => null);
    if (this.url) this.startPushing();
  }

  async start() {
    this.url = await api.remoteStart();
    this.startPushing();
  }

  async stop() {
    await api.remoteStop();
    this.url = null;
    if (this.timer) clearInterval(this.timer);
    this.timer = null;
  }

  private startPushing() {
    if (this.timer) return;
    this.timer = setInterval(() => {
      const t = player.current;
      api
        .remoteUpdate({
          title: t?.title ?? '',
          artist: t?.artist ?? '',
          album: t?.album ?? '',
          playing: player.playing,
          position: player.position,
          duration: player.duration,
          live: isLive(t),
          volume: player.volume,
          accent: getComputedStyle(document.documentElement).getPropertyValue('--accent').trim(),
        })
        .catch(() => {});
    }, 1000);
  }
}

export const remote = new RemoteControl();

// ---------- Discord status ----------

/** The page a song came from, for Discord's button. */
function songPage(t: Track): { url: string; label: string } | null {
  if (t.uri.startsWith('youtube:'))
    return { url: `https://www.youtube.com/watch?v=${t.uri.slice(8)}`, label: 'Listen on YouTube' };
  if (t.uri.startsWith('ytdlp://'))
    return { url: t.uri.slice(8), label: `Open on ${t.album || 'the web'}` };
  return null;
}

let sentKey = '';
let sentPos = 0;
let sentAt = 0;

/** Sends Discord the song when it changes, pauses, resumes or jumps (not every tick). */
function discordTick() {
  const t = player.current;
  if (!settings.discordPresence || !t) {
    if (sentKey !== 'off') {
      sentKey = 'off';
      api.discordUpdate(null).catch(() => {});
    }
    return;
  }
  const now = Date.now();
  const key = `${t.id}|${player.playing}`;
  const expected = player.playing ? sentPos + (now - sentAt) / 1000 : sentPos;
  if (key === sentKey && Math.abs(player.position - expected) < 3) return;
  sentKey = key;
  sentPos = player.position;
  sentAt = now;
  const page = songPage(t);
  const art = artUrl(t.art);
  const presence: DiscordPresence = {
    title: t.title || 'Unknown song',
    artist: t.artist || 'Unknown artist',
    album: t.album,
    art: art?.startsWith('https://') ? art : null,
    playing: player.playing,
    position: player.position,
    duration: player.duration || t.duration,
    live: isLive(t),
    url: page?.url ?? null,
    url_label: page?.label ?? null,
  };
  api.discordUpdate(presence).catch(() => {});
}

// ---------- Android media notification ----------

let phoneKey = '';
let phonePos = 0;
let phoneAt = 0;

/** Keeps the phone's media notification (and with it, background playback) in step. */
function phoneTick() {
  const t = player.current;
  const key = t
    ? `${t.id}|${player.playing}|${Math.round(player.duration)}|${t.favorite}|${player.shuffle}|${player.fx.karaoke > 0}`
    : 'off';
  // Also resend after a seek, so the lock screen's progress bar stays right.
  const expected = player.playing ? phonePos + (Date.now() - phoneAt) / 1000 : phonePos;
  if (key === phoneKey && Math.abs(player.position - expected) < 3) return;
  phoneKey = key;
  phonePos = player.position;
  phoneAt = Date.now();
  if (!t) {
    api.phoneNowPlaying({ title: '', artist: '', playing: false, stop: true }).catch(() => {});
    return;
  }
  api
    .phoneNowPlaying({
      title: t.title || 'Unknown song',
      artist: t.artist || '',
      playing: player.playing,
      favorite: t.favorite,
      shuffle: player.shuffle,
      karaoke: player.fx.karaoke > 0,
      art: artUrl(t.art),
      duration: isLive(t) ? 0 : player.duration || t.duration || 0,
      position: player.position,
    })
    .catch(() => (phoneKey = ''));
}

// ---------- tray icon ----------

let trayKey = '';
function trayTick() {
  const t = player.current;
  const song = t ? [t.title, t.artist].filter(Boolean).join(' · ') : '';
  const key = `${song}|${player.playing}`;
  if (key === trayKey) return;
  trayKey = key;
  api.traySong(song, player.playing).catch(() => {});
}

if (isPhone) setInterval(phoneTick, 1000);
else if (isTauri) {
  setInterval(discordTick, 1500);
  setInterval(trayTick, 700);
}

// ---------- mini player ----------

let saved: { w: number; h: number } | null = null;

export async function setMini(on: boolean) {
  if (on && isVideo(player.current)) {
    // YouTube's player must stay visible at 200×200 or more, which the mini window can't fit.
    toast('The mini player is not available while a YouTube video plays');
    return;
  }
  nav.mini = on;
  if (!isTauri) return;
  const { getCurrentWindow, LogicalSize } = await import('@tauri-apps/api/window');
  const w = getCurrentWindow();
  if (on) {
    const size = await w.innerSize();
    const scale = await w.scaleFactor();
    saved = { w: size.width / scale, h: size.height / scale };
    await w.setMinSize(new LogicalSize(300, 110));
    await w.setSize(new LogicalSize(380, 128));
    await w.setAlwaysOnTop(true);
  } else {
    await w.setAlwaysOnTop(false);
    await w.setMinSize(new LogicalSize(380, 560));
    await w.setSize(new LogicalSize(saved?.w ?? 1280, saved?.h ?? 820));
  }
}

// ---------- album-art theme ----------

export const theme = $state({
  /** Colour of the playing song's cover. */
  tint: null as string | null,
});
let lastArt: string | null = null;

export async function updateArtAccent() {
  const art = artUrl(deck.current?.art);
  if (art === lastArt) return;
  lastArt = art;
  const tint = art ? await accentFromImage(art) : null;
  // A faster skip may have asked for the next cover in the meantime.
  if (art === lastArt) theme.tint = tint;
}
