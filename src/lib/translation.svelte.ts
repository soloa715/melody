// A translation under each line of the lyrics, and the lyrics in Latin letters for those
// who don't read their script. Off until turned on: the lyrics are sent to Google then.

import { api, type Translated } from './api';
import type { Lyrics } from './lyrics';
import { settings, type MenuItem } from './state.svelte';

export const LANGUAGES: Record<string, string> = {
  ar: 'Arabic',
  en: 'English',
  fr: 'French',
  de: 'German',
  hu: 'Hungarian',
  it: 'Italian',
  pl: 'Polish',
  pt: 'Portuguese',
  ro: 'Romanian',
  ru: 'Russian',
  es: 'Spanish',
  tr: 'Turkish',
};

/** Whether part of the text can't be read by someone who only knows Latin letters. */
export const foreignScript = (text: string) => /[^\P{L}\p{Script=Latin}]/u.test(text);

class Translation {
  private found = $state.raw<{ key: string; lines: string[]; answer: Translated } | null>(null);
  busy = $state(false);
  error = $state('');
  private asked = '';

  get on() {
    return !!settings.lyricLanguage || settings.lyricLatin;
  }

  private wants(lyrics: Lyrics | null) {
    if (!lyrics || !this.on) return null;
    const lines = lyrics.lines.map((l) => l.text || l.words.map((w) => w.text).join(' '));
    const all = lines.join('\n');
    if (!all.trim() || (!settings.lyricLanguage && !foreignScript(all))) return null;
    const to = settings.lyricLanguage || 'en';
    return { lines, to, key: `${to}|${all}` };
  }

  /** Looks the translation up when the lyrics or the settings changed. */
  async follow(lyrics: Lyrics | null, again = false) {
    const want = this.wants(lyrics);
    if (!want) {
      this.asked = this.error = '';
      this.busy = false;
      return;
    }
    if (want.key === this.asked && !again) return;
    this.asked = want.key;
    this.error = '';
    this.busy = true;
    try {
      const answer = await api.translateLyrics(want.lines, want.to);
      if (this.asked === want.key) this.found = { ...want, answer };
    } catch (e) {
      if (this.asked === want.key) this.error = String(e);
    } finally {
      if (this.asked === want.key) this.busy = false;
    }
  }

  /** What stands under each line of these lyrics. */
  under(lyrics: Lyrics): { latin: string; meaning: string }[] {
    const want = this.wants(lyrics);
    if (!want || this.found?.key !== want.key) return [];
    const { latin, lines } = this.found.answer;
    return want.lines.map((text, i) => ({
      latin: settings.lyricLatin && foreignScript(text) ? (latin[i] ?? '') : '',
      meaning: settings.lyricLanguage ? (lines[i] ?? '') : '',
    }));
  }

  menu(): MenuItem[] {
    const mark = (on: boolean) => (on ? '✓ ' : '');
    return [
      {
        label: `${mark(settings.lyricLatin)}Show in Latin letters`,
        action: () => (settings.lyricLatin = !settings.lyricLatin),
      },
      {
        label: `${mark(!settings.lyricLanguage)}No translation`,
        action: () => (settings.lyricLanguage = ''),
      },
      ...Object.entries(LANGUAGES).map(([code, name]) => ({
        label: mark(settings.lyricLanguage === code) + name,
        action: () => (settings.lyricLanguage = code),
      })),
    ];
  }
}

export const translation = new Translation();
