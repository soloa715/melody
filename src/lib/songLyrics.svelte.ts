// The lyrics of the playing song: finding, editing and choosing them. Shared by the
// desktop and phone Now Playing screens.

import { untrack } from 'svelte';
import { api, type LyricsChoice, type Track } from './api';
import { parseLyrics, type Lyrics } from './lyrics';
import { deck } from './deck.svelte';
import { settings, toast } from './state.svelte';
import { speech } from './speech.svelte';

const stamp = (t: number) => {
  const m = Math.floor(t / 60);
  return `[${String(m).padStart(2, '0')}:${(t - m * 60).toFixed(2).padStart(5, '0')}]`;
};

class SongLyrics {
  lyrics = $state.raw<Lyrics | null>(null);
  status = $state<'idle' | 'loading' | 'none' | 'instrumental' | 'error'>('idle');
  editing = $state(false);
  draft = $state('');
  picking = $state(false);
  pickQuery = $state('');
  pickBusy = $state(false);
  choices = $state<LyricsChoice[] | null>(null);
  private loadedFor = '';

  /** Loads the lyrics when the song changed; does nothing otherwise. */
  follow(id: string | undefined) {
    if (!id || id === this.loadedFor) return;
    this.loadedFor = id;
    this.editing = false;
    this.picking = false;
    untrack(() => this.load(settings.autoFetchLyrics));
  }

  private show(text: string, source: string) {
    if (text.trim()) {
      this.lyrics = parseLyrics(text, source);
      this.status = 'idle';
    } else {
      this.lyrics = null;
      this.status = source === 'saved' ? 'none' : 'instrumental';
    }
  }

  async load(online: boolean) {
    const track = deck.current;
    if (!track) return;
    const id = track.id;
    this.lyrics = null;
    if (track.source === 'radio' || track.source === 'podcast') {
      this.status = 'none';
      return;
    }
    this.status = 'loading';
    try {
      const snap = $state.snapshot(track) as Track;
      // Online matching needs the song's length to tell same-named songs apart; songs
      // from search often only learn it once playback starts.
      if (online && !snap.duration) {
        for (let i = 0; i < 20 && !deck.duration && deck.current?.id === id; i++)
          await new Promise((r) => setTimeout(r, 250));
        if (deck.current?.id !== id) return;
        if (isFinite(deck.duration)) snap.duration = deck.duration;
      }
      const found = await api.getLyrics(snap, online);
      if (deck.current?.id !== id) return;
      if (found) this.show(found.text, found.source);
      else {
        this.status = 'none';
        if (online && settings.speechAuto) this.make(true);
      }
    } catch (e) {
      if (deck.current?.id === id) this.status = 'error';
      console.warn(e);
    }
  }

  /** Writes lyrics by listening to the song. `auto`: nobody asked, so stay quiet. */
  async make(auto = false) {
    const t = deck.current;
    if (!t || !speech.ready) return;
    const track = $state.snapshot(t) as Track;
    try {
      const made = await speech.make(track, auto);
      if (!made) return;
      if (deck.current?.id === track.id) this.show(made.text, made.source);
      if (!auto) toast(`Lyrics written for "${track.title}"`);
    } catch (e) {
      if (auto) console.warn(e);
      else toast(String(e), 'error');
    }
  }

  startEdit() {
    const l = this.lyrics;
    this.draft =
      l?.lines.map((x) => (l.synced ? stamp(x.start) + x.text : x.text)).join('\n') ?? '';
    this.picking = false;
    this.editing = true;
  }

  async saveEdit() {
    const t = deck.current;
    if (!t) return;
    await api.saveLyrics(t.id, this.draft);
    this.show(this.draft, 'saved');
    this.editing = false;
    toast('Lyrics saved');
  }

  async startPick() {
    const t = deck.current;
    if (!t) return;
    this.editing = false;
    this.picking = true;
    this.choices = null;
    this.pickQuery = await api
      .lyricsQuery(t.title, t.artist)
      .catch(() => `${t.artist} ${t.title}`.trim());
    this.searchChoices();
  }

  async searchChoices() {
    if (!this.pickQuery.trim()) return;
    this.pickBusy = true;
    try {
      const length = deck.duration || deck.current?.duration || 0;
      this.choices = await api.lyricsChoices(this.pickQuery, length);
    } catch (e) {
      this.choices = [];
      toast(`Couldn't search lyrics: ${e}`);
    } finally {
      this.pickBusy = false;
    }
  }

  async choose(c: LyricsChoice) {
    const id = deck.current?.id;
    if (!id) return;
    this.pickBusy = true;
    try {
      const found = await api.chooseLyrics(id, c.id);
      if (deck.current?.id !== id) return;
      this.picking = false;
      if (found.text.trim()) this.show(found.text, found.source);
      else {
        this.lyrics = null;
        this.status = 'instrumental';
      }
      toast('Lyrics saved for this song');
    } catch (e) {
      toast(`Couldn't load those lyrics: ${e}`);
    } finally {
      this.pickBusy = false;
    }
  }

  async hide() {
    const t = deck.current;
    if (!t) return;
    await api.saveLyrics(t.id, '');
    this.picking = false;
    this.lyrics = null;
    this.status = 'none';
    toast('Lyrics hidden for this song');
  }

  async refetch() {
    const t = deck.current;
    if (!t) return;
    await api.deleteSavedLyrics(t.id);
    this.load(true);
  }
}

export const songLyrics = new SongLyrics();
