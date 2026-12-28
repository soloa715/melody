// How playlists look and where they stand: pinned, in a folder, with a cover of their
// own. Kept in the database, so other devices get them too.

import { SvelteMap } from 'svelte/reactivity';
import { api } from './api';

export interface Look {
  pinned?: boolean;
  folder?: string;
  /** A small picture as a data: address. */
  cover?: string;
}

export interface Arranged<T> {
  pinned: T[];
  folders: { name: string; items: T[] }[];
  rest: T[];
}

/** Pinned playlists first, then folders by name, then the others in their own order. */
export function arrange<T extends { id: string }>(
  list: T[],
  of: (id: string) => Look,
): Arranged<T> {
  const out: Arranged<T> = { pinned: [], folders: [], rest: [] };
  const folders = new Map<string, T[]>();
  for (const p of list) {
    const { pinned, folder } = of(p.id);
    if (pinned) out.pinned.push(p);
    else if (folder) folders.set(folder, [...(folders.get(folder) ?? []), p]);
    else out.rest.push(p);
  }
  out.folders = [...folders]
    .map(([name, items]) => ({ name, items }))
    .sort((a, b) => a.name.localeCompare(b.name));
  return out;
}

const OPEN_KEY = 'melody.openFolders';

class Looks {
  private all = new SvelteMap<string, Look>();
  /** Folders that are open in the lists; only on this device. */
  open = $state<string[]>(JSON.parse(localStorage.getItem(OPEN_KEY) ?? '[]'));

  of = (id: string): Look => this.all.get(id) ?? {};

  async refresh() {
    const list = await api.getLooks().catch(() => null);
    if (!list) return;
    this.all.clear();
    for (const [id, json] of list) {
      try {
        this.all.set(id, JSON.parse(json));
      } catch {
        // Written by a version that does it differently.
      }
    }
  }

  async set(id: string, change: Look) {
    const look: Look = { ...this.of(id), ...change };
    for (const k of Object.keys(look) as (keyof Look)[]) if (!look[k]) delete look[k];
    this.all.set(id, look);
    await api.setLook(id, JSON.stringify(look));
  }

  /** Names of the folders in use. */
  get folders(): string[] {
    const names = [...this.all.values()].map((l) => l.folder).filter((f): f is string => !!f);
    return [...new Set(names)].sort((a, b) => a.localeCompare(b));
  }

  /** Gives a folder another name; an empty one takes its playlists out. */
  async renameFolder(from: string, to: string) {
    for (const [id, l] of [...this.all]) if (l.folder === from) await this.set(id, { folder: to });
    if (to && this.open.includes(from)) this.toggle(to, true);
    this.toggle(from, false);
  }

  toggle(folder: string, on = !this.open.includes(folder)) {
    this.open = this.open.filter((f) => f !== folder);
    if (on) this.open.push(folder);
    localStorage.setItem(OPEN_KEY, JSON.stringify(this.open));
  }
}

export const looks = new Looks();

/** Lets the user pick a picture and makes it a small square. */
export function pickCover(): Promise<string | null> {
  return new Promise((done, fail) => {
    const input = document.createElement('input');
    input.type = 'file';
    input.accept = 'image/*';
    input.oncancel = () => done(null);
    input.onchange = () => {
      const file = input.files?.[0];
      if (!file) return done(null);
      square(file).then(done, fail);
    };
    input.click();
  });
}

const SIDE = 360;

async function square(file: File): Promise<string> {
  const url = URL.createObjectURL(file);
  try {
    const img = new Image();
    img.src = url;
    await img.decode().catch(() => {
      throw "Melody can't open that picture";
    });
    const side = Math.min(img.naturalWidth, img.naturalHeight);
    const c = document.createElement('canvas');
    c.width = c.height = SIDE;
    const ctx = c.getContext('2d')!;
    ctx.fillStyle = '#17191c';
    ctx.fillRect(0, 0, SIDE, SIDE);
    ctx.drawImage(
      img,
      (img.naturalWidth - side) / 2,
      (img.naturalHeight - side) / 2,
      side,
      side,
      0,
      0,
      SIDE,
      SIDE,
    );
    return c.toDataURL('image/jpeg', 0.82);
  } finally {
    URL.revokeObjectURL(url);
  }
}
