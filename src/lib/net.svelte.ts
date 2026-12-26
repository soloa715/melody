// Phones: whether the internet costs data right now, for the data saver.

import { api, isPhone } from './api';
import { settings } from './state.svelte';

class Net {
  /** On mobile data, or Wi-Fi that's marked as paid by use. */
  metered = $state(false);

  async check() {
    if (!isPhone) return;
    this.metered = await api.setDataSaver(settings.dataSaver).catch(() => this.metered);
  }

  /** Downloads wait for Wi-Fi. */
  get waits() {
    return isPhone && settings.wifiDownloads && this.metered;
  }

  start() {
    if (!isPhone) return;
    this.check();
    setInterval(() => this.check(), 15_000);
    addEventListener('online', () => this.check());
    document.addEventListener('visibilitychange', () => document.hidden || this.check());
    const connection = (navigator as { connection?: EventTarget }).connection;
    connection?.addEventListener('change', () => this.check());
  }
}

export const net = new Net();
