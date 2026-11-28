// Settings Store - Application settings persistence

import { writable, derived } from 'svelte/store';
import { invoke } from '$utils/tauri';
import type { Settings, WindowState } from '$lib/types';

const DEFAULT_SETTINGS: Settings = {
  theme: 'system',
  equalizer: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  crossfade: 0,
  normalize_volume: false,
  gapless_playback: true,
  show_lyrics: true,
  lyrics_font_size: 1.0,
  lyrics_animation_speed: 1.0,
  background_blur: 0.5,
  auto_fetch_lyrics: true,
  lyrics_provider: 'lrclib',
  last_folder: undefined,
  window_state: undefined,
};

export const settings = writable<Settings>(DEFAULT_SETTINGS);
export const settingsLoading = writable(false);

// Derived: effective theme (resolves 'system' to actual)
export const effectiveTheme = derived(settings, ($s) => {
  if ($s.theme !== 'system') return $s.theme;
  if (typeof window !== 'undefined') {
    return window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
  }
  return 'dark';
});

// Load settings from backend
export async function loadSettings() {
  settingsLoading.set(true);
  try {
    const s = await invoke<Settings>('get_settings');
    settings.set({ ...DEFAULT_SETTINGS, ...s });
    applyTheme(s.theme);
  } catch (e) {
    console.error('Failed to load settings:', e);
    // Apply default theme
    applyTheme('system');
  } finally {
    settingsLoading.set(false);
  }
}

// Save settings to backend
export async function saveSettings(newSettings: Partial<Settings>) {
  settings.update(s => {
    const merged = { ...s, ...newSettings };
    invoke('set_settings', { settings: merged }).catch(console.error);
    applyTheme(merged.theme);
    return merged;
  });
}

// Update single setting
export async function setSetting<K extends keyof Settings>(key: K, value: Settings[K]) {
  settings.update(s => {
    const merged = { ...s, [key]: value };
    invoke('set_settings', { settings: merged }).catch(console.error);
<<<<<<< Updated upstream
    if (key === 'theme' && typeof value === 'string') applyTheme(value as Settings['theme']);
=======
    if (key === 'theme') applyTheme(value as Settings['theme']);
>>>>>>> Stashed changes
    return merged;
  });
}

// Reset to defaults
export async function resetSettings() {
  await invoke('set_settings', { settings: DEFAULT_SETTINGS });
  settings.set(DEFAULT_SETTINGS);
  applyTheme('system');
}

// Apply theme to document
function applyTheme(theme: Settings['theme']) {
  if (typeof document === 'undefined') return;

  const effective = theme === 'system'
    ? (window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light')
    : theme;

  document.documentElement.setAttribute('data-theme', effective);
  document.documentElement.classList.remove('theme-dark', 'theme-light');
  document.documentElement.classList.add(`theme-${effective}`);

  // Listen for system theme changes
  if (theme === 'system') {
    const mediaQuery = window.matchMedia('(prefers-color-scheme: dark)');
    const handler = (e: MediaQueryListEvent) => {
      const newTheme = e.matches ? 'dark' : 'light';
      document.documentElement.setAttribute('data-theme', newTheme);
      document.documentElement.classList.remove('theme-dark', 'theme-light');
      document.documentElement.classList.add(`theme-${newTheme}`);
    };
    mediaQuery.addEventListener?.('change', handler);
  }
}

// Initialize theme on load
if (typeof document !== 'undefined') {
  // Will be called properly after loadSettings()
  document.documentElement.classList.add('theme-dark');
}

// Export actions for specific settings
export const actions = {
  setTheme: (theme: Settings['theme']) => setSetting('theme', theme),
  setEqualizer: (eq: number[]) => setSetting('equalizer', eq),
  setCrossfade: (seconds: number) => setSetting('crossfade', seconds),
  toggleNormalizeVolume: () => settings.update(s => ({ ...s, normalize_volume: !s.normalize_volume })),
  toggleGapless: () => settings.update(s => ({ ...s, gapless_playback: !s.gapless_playback })),
  toggleLyrics: () => settings.update(s => ({ ...s, show_lyrics: !s.show_lyrics })),
  setLyricsFontSize: (size: number) => setSetting('lyrics_font_size', size),
  setLyricsAnimationSpeed: (speed: number) => setSetting('lyrics_animation_speed', speed),
  setBackgroundBlur: (blur: number) => setSetting('background_blur', blur),
  toggleAutoFetchLyrics: () => settings.update(s => ({ ...s, auto_fetch_lyrics: !s.auto_fetch_lyrics })),
  setLyricsProvider: (provider: string) => setSetting('lyrics_provider', provider),
  setLastFolder: (folder: string) => setSetting('last_folder', folder),
  setWindowState: (state: WindowState) => setSetting('window_state', state),
};