// The playlists, albums and artists played last, for "Continue listening" on Home.

import type { Route } from './state.svelte';

export interface Recent {
  route: Route;
  title: string;
  /** "Playlist", "Album"… */
  kind: string;
  art: string | null;
  round: boolean;
}

const KEY = 'melody.recents';
const MAX = 12;

function load(): Recent[] {
  try {
    return JSON.parse(localStorage.getItem(KEY) ?? '[]');
  } catch {
    return [];
  }
}

class Recents {
  list = $state<Recent[]>(load());

  add(r: Recent) {
    const key = JSON.stringify(r.route);
    // Big pictures of one's own would fill the storage; they're looked up again.
    const small = { ...r, art: r.art?.startsWith('data:') ? null : r.art };
    this.list = [small, ...this.list.filter((x) => JSON.stringify(x.route) !== key)].slice(0, MAX);
    localStorage.setItem(KEY, JSON.stringify(this.list));
  }
}

export const recents = new Recents();
