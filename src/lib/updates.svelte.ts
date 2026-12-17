// Melody's built-in updater: checks GitHub releases at start and every 12 hours, and
// installs a new version with one click (the backend downloads, verifies and restarts).

import { api, isTauri, type UpdateInfo } from './api';
import { toast } from './state.svelte';

const DISMISS_KEY = 'melody.updateDismissed';

class Updates {
  info = $state<UpdateInfo | null>(null);
  checking = $state(false);
  installing = $state(false);
  error = $state<string | null>(null);
  dismissed = $state(localStorage.getItem(DISMISS_KEY) ?? '');
  /** Show the banner: a newer version that wasn't dismissed. */
  banner = $derived(!!this.info?.available && this.dismissed !== this.info.latest);

  start() {
    // The browser demo shows the banner with fake data.
    if (!isTauri && !import.meta.env.DEV) return;
    this.check(false);
    setInterval(() => this.check(false), 12 * 3600 * 1000);
  }

  async check(manual = true) {
    if (this.checking) return;
    this.checking = true;
    this.error = null;
    try {
      this.info = await api.updateCheck();
      if (manual && !this.info.available) toast(`Melody ${this.info.current} is up to date`);
    } catch (e) {
      this.error = String(e);
      if (manual) toast(this.error, 'error');
    } finally {
      this.checking = false;
    }
  }

  async install() {
    if (this.installing) return;
    this.installing = true;
    try {
      toast('Downloading the update…');
      const page = await api.updateInstall();
      // Only returns when this copy can't update itself: open the release page.
      if (page) {
        if (isTauri) {
          const { openUrl } = await import('@tauri-apps/plugin-opener');
          await openUrl(page);
        } else window.open(page, '_blank');
        toast('Opened the download page for the new version');
      }
    } catch (e) {
      toast(String(e), 'error');
    } finally {
      this.installing = false;
    }
  }

  dismiss() {
    if (!this.info) return;
    this.dismissed = this.info.latest;
    localStorage.setItem(DISMISS_KEY, this.info.latest);
  }
}

export const updates = new Updates();
