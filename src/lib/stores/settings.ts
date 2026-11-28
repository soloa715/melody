// Settings Store - Application settings persistence

import { writable, derived } from 'svelte/store';
import { invoke } from '$utils/tauri';
import type { Settings } from '$lib/types';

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

// Apply theme to document
function applyTheme(_theme: Settings['theme']) {
  if (typeof document === 'undefined') return;
}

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

    if (key === 'theme' && typeof value === 'string') applyTheme(value as Settings['theme']);
    return merged;
  });
}

// Reset to defaults
export async function resetSettings() {
  await invoke('set_settings', { settings: DEFAULT_SETTINGS });
  settings.set(DEFAULT_SETTINGS);
  applyTheme('system');
}
