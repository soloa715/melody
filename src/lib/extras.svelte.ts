// Web remote, mini player and album-art theme: small features that tie the player,
// the window and the backend together.

import { api, artUrl, isLive, isTauri, onEvent } from './api';
import { accentFromImage } from './artColor';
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

onEvent<{ c: string; v?: number }>('remote-command', ({ c, v }) => {
  if (c === 'toggle') player.toggle();
  else if (c === 'next') player.next();
  else if (c === 'prev') player.prev();
  else if (c === 'volume' && typeof v === 'number') player.setVolume(v);
  else if (c === 'seek' && typeof v === 'number') player.seek(v);
});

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

/** The accent colour to use now: from the cover when that setting is on. */
export const theme = $state({ artAccent: null as string | null });
let lastArt: string | null = null;

export async function updateArtAccent() {
  const art = settings.artTheme ? artUrl(player.current?.art) : null;
  if (art === lastArt) return;
  lastArt = art;
  theme.artAccent = art ? await accentFromImage(art) : null;
}
