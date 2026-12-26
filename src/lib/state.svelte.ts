// App-wide state: library data, navigation, settings and toasts.

import {
  api,
  isLive,
  isPhone,
  onEvent,
  type Album,
  type Artist,
  type Item,
  type Playlist,
  type ScanProgress,
  type Server,
  type SmartPlaylist,
  type Track,
} from './api';
import { player } from './player.svelte';
import { downloads } from './downloads.svelte';
import { alreadyIn, mainArtist, pickAlbum, pickArtist } from './find';
import { arrange, looks } from './looks.svelte';
import { ytdlpMenu } from './ytdlp.svelte';

// ---------- library ----------

class Library {
  tracks = $state<Track[]>([]);
  albums = $state<Album[]>([]);
  artists = $state<Artist[]>([]);
  playlists = $state<Playlist[]>([]);
  folders = $state<string[]>([]);
  servers = $state<Server[]>([]);
  podcasts = $state<Item[]>([]);
  smart = $state<SmartPlaylist[]>([]);
  scan = $state<ScanProgress | null>(null);
  loaded = $state(false);
  /** Bumped after every change so views showing derived data can reload. */
  version = $state(0);

  async refresh() {
    const [tracks, albums, artists, playlists, folders, servers, podcasts, smart] =
      await Promise.all([
        api.getTracks(),
        api.getAlbums(),
        api.getArtists(),
        api.getPlaylists(),
        api.getFolders(),
        api.getServers(),
        api.podcastSubscriptions(),
        api.getSmartPlaylists(),
        looks.refresh(),
      ]);
    this.smart = smart;
    this.servers = servers;
    this.podcasts = podcasts;
    this.tracks = tracks;
    this.albums = albums;
    this.artists = artists;
    this.playlists = playlists;
    this.folders = folders;
    this.loaded = true;
    this.version++;
  }

  async refreshPlaylists() {
    [this.playlists, this.smart] = await Promise.all([api.getPlaylists(), api.getSmartPlaylists()]);
    this.version++;
  }

  /** Rescans every folder. `quiet` skips the toast when nothing changed (used at startup). */
  async rescan(quiet = false) {
    if (this.scan && !this.scan.done) return;
    this.scan = { scanned: 0, total: 0, added: 0, removed: 0, errors: 0, done: false };
    try {
      const r = await api.scanLibrary();
      this.scan = r;
      if (quiet && !r.added && !r.removed) return;
      await this.refresh();
      const parts = [`${r.added} added`];
      if (r.removed) parts.push(`${r.removed} removed`);
      if (r.errors) parts.push(`${r.errors} unreadable`);
      toast(`Library updated: ${parts.join(', ')}`);
    } catch (e) {
      this.scan = null;
      toast(String(e), 'error');
    }
  }

  async addFolder(path: string) {
    await api.addFolder(path);
    this.folders = await api.getFolders();
    await this.rescan();
  }

  async removeFolder(path: string) {
    await api.removeFolder(path);
    await this.refresh();
  }

  async refreshSources() {
    [this.servers, this.podcasts] = await Promise.all([
      api.getServers(),
      api.podcastSubscriptions(),
    ]);
  }

  async toggleFavorite(t: Track) {
    const fav = !t.favorite;
    await saveOnline([t]);
    await api.setFavorite(t.id, fav);
    for (const x of this.tracks) if (x.id === t.id) x.favorite = fav;
    t.favorite = fav;
    player.patchTrack(t.id, { favorite: fav });
    this.version++;
  }
}

export const library = new Library();

/** Online tracks must be saved before they can be favourited or put in a playlist. */
export async function saveOnline(tracks: Track[]) {
  const online = tracks.filter((t) => t.source !== 'local');
  if (online.length) await api.importTracks($state.snapshot(online) as Track[]);
}

onEvent<ScanProgress>('scan-progress', (p) => {
  library.scan = p;
});

// Imported songs got their covers in the background.
onEvent('covers-updated', () => library.refresh());

// Files changed in a watched folder and the backend already rescanned.
onEvent<ScanProgress>('library-changed', async (p) => {
  await library.refresh();
  const parts = [];
  if (p.added) parts.push(`${p.added} added`);
  if (p.removed) parts.push(`${p.removed} removed`);
  if (parts.length) toast(`Folder change picked up: ${parts.join(', ')}`);
});

// ---------- navigation ----------

export type Route =
  | { name: 'home' }
  | { name: 'library' }
  | { name: 'songs' }
  | { name: 'albums' }
  | { name: 'album'; album: string; artist: string }
  | { name: 'artists' }
  | { name: 'artist'; artist: string }
  | { name: 'favorites' }
  | { name: 'playlist'; id: string }
  | { name: 'search'; query: string }
  | { name: 'settings'; page?: string }
  | { name: 'downloads' }
  | { name: 'server'; id: string }
  | { name: 'item'; source: string; kind: string; id: string; title?: string }
  | { name: 'connect' }
  | { name: 'import' }
  | { name: 'smart'; id: string }
  | { name: 'duplicates' }
  | { name: 'recap' }
  | { name: 'spotify' };

class Nav {
  route = $state<Route>({ name: 'home' });
  history = $state<Route[]>([]);
  /** How the current page was reached, for the page animation. */
  move: 'forward' | 'back' | 'tab' = 'tab';
  nowPlaying = $state(false);
  queueOpen = $state(false);
  soundOpen = $state(false);
  devicesOpen = $state(false);
  /** Compact always-on-top window. */
  mini = $state(false);

  go(r: Route) {
    this.move = 'forward';
    this.history.push(this.route);
    if (this.history.length > 50) this.history.shift();
    this.route = r;
    this.nowPlaying = false;
  }

  /** A tab at the bottom of the phone layout: starts over from there. Back leads home. */
  tab(r: Route) {
    this.move = 'tab';
    this.history = r.name === 'home' ? [] : [{ name: 'home' }];
    this.route = r;
    this.nowPlaying = false;
  }

  /** Changes the page without adding a step to go back to (typing a search). */
  replace(r: Route) {
    this.route = r;
  }

  /** What lies over the page, topmost first, and how to close it. */
  private overlays(): (() => void)[] {
    const all: [boolean, () => void][] = [
      [asker.open, () => asker.finish(false)],
      [chooser.open, () => chooser.finish(-1)],
      [menu.open, () => menu.close()],
      [tagEditor.tracks.length > 0, () => tagEditor.close()],
      [this.devicesOpen, () => (this.devicesOpen = false)],
      [this.queueOpen, () => (this.queueOpen = false)],
      [this.soundOpen, () => (this.soundOpen = false)],
      [this.nowPlaying, () => (this.nowPlaying = false)],
    ];
    return all.filter(([open]) => open).map(([, close]) => close);
  }

  /** How many times "back" does something before it leaves the app. */
  get depth() {
    return this.history.length + this.overlays().length;
  }

  back() {
    const [top] = this.overlays();
    if (top) return top();
    this.move = 'back';
    const r = this.history.pop();
    if (r) this.route = r;
  }
}

export const nav = new Nav();

/** Android's back button (or gesture) goes through the web view's history. Keeps one
 * history entry per open page and overlay, so back closes them one by one. */
export function followBackButton() {
  if (!isPhone) return;
  let entries = 0;
  let rewinding = false;
  const match = () => {
    if (rewinding) return;
    const depth = nav.depth;
    for (; entries < depth; entries++) history.pushState(null, '');
    if (entries > depth) {
      // Something was closed on screen: drop its entries without acting on them.
      rewinding = true;
      history.go(depth - entries);
      entries = depth;
    }
  };
  addEventListener('popstate', () => {
    if (rewinding) rewinding = false;
    else {
      entries = Math.max(0, entries - 1);
      nav.back();
    }
    match();
  });
  $effect(match);
}

// ---------- settings ----------

export interface Settings {
  theme: 'dark' | 'light' | 'system';
  accent: string;
  autoFetchLyrics: boolean;
  lyricSize: number;
  lyricAnimations: boolean;
  blurBackground: boolean;
  /** Take the accent colour from the playing song's cover. */
  artTheme: boolean;
  /** Make the words that matter most stand out in the lyrics. */
  lyricHighlights: 'off' | 'subtle' | 'full';
  /** Page, list and button animations. */
  motion: boolean;
  /** Short vibrations on phones for swipes and likes. */
  haptics: boolean;
  /** Phones: don't let the screen turn off while the lyrics are open. */
  lyricsAwake: boolean;
  /** Show what's playing on Discord. */
  discordPresence: boolean;
  /** What listens to songs to write their lyrics: a model in Melody or in Ollama. */
  speech: 'off' | 'melody' | 'ollama';
  speechModel: string;
  ollamaAddress: string;
  ollamaModel: string;
  /** The language songs are sung in, or '' to let the model tell. */
  speechLanguage: string;
  /** Write lyrics by itself when none are found. */
  speechAuto: boolean;
  /** Built-in models run on the graphics card when there is one. */
  speechGpu: boolean;
  /** Language of the translation under the lyrics, or '' for none. */
  lyricLanguage: string;
  /** Show Arabic, Japanese… lyrics in Latin letters too. */
  lyricLatin: boolean;
  /** Phones: smaller songs on mobile data. */
  dataSaver: boolean;
  /** Phones: downloads wait for Wi-Fi. */
  wifiDownloads: boolean;
}

const DEFAULTS: Settings = {
  theme: 'dark',
  accent: '#f0b44c',
  autoFetchLyrics: true,
  lyricSize: 1,
  lyricAnimations: true,
  blurBackground: true,
  artTheme: false,
  discordPresence: true,
  lyricHighlights: 'full',
  motion: true,
  haptics: true,
  lyricsAwake: true,
  speech: 'off',
  speechModel: '',
  ollamaAddress: 'http://localhost:11434',
  ollamaModel: '',
  speechLanguage: '',
  speechAuto: false,
  speechGpu: true,
  lyricLanguage: '',
  lyricLatin: false,
  dataSaver: true,
  wifiDownloads: true,
};

function loadSettings(): Settings {
  try {
    const saved = { ...DEFAULTS, ...JSON.parse(localStorage.getItem('melody.settings') ?? '{}') };
    // The old default accent moves to Lab gold with the new look.
    if (saved.accent === '#00d9ff') saved.accent = DEFAULTS.accent;
    return saved;
  } catch {
    return { ...DEFAULTS };
  }
}

export const settings = $state<Settings>(loadSettings());

export function saveSettings() {
  localStorage.setItem('melody.settings', JSON.stringify($state.snapshot(settings)));
}

// ---------- toasts ----------

export interface Toast {
  id: number;
  text: string;
  kind: 'info' | 'error';
  /** Takes back what the message is about. */
  undo?: () => void;
}

export const toasts = $state<Toast[]>([]);
let toastId = 0;

export function toast(text: string, kind: Toast['kind'] = 'info', undo?: () => void) {
  const id = ++toastId;
  toasts.push({ id, text, kind, undo });
  setTimeout(() => dismiss(id), undo ? 8000 : 4000);
}

export function dismiss(id: number) {
  const i = toasts.findIndex((t) => t.id === id);
  if (i >= 0) toasts.splice(i, 1);
}

// ---------- text prompt (window.prompt isn't available in every webview) ----------

class Ask {
  open = $state(false);
  title = $state('');
  placeholder = $state('');
  value = $state('');
  private resolve: ((v: string | null) => void) | null = null;

  ask(title: string, placeholder = '', value = ''): Promise<string | null> {
    this.resolve?.(null);
    this.title = title;
    this.placeholder = placeholder;
    this.value = value;
    this.open = true;
    return new Promise((r) => (this.resolve = r));
  }

  finish(ok: boolean) {
    const v = this.value.trim();
    this.open = false;
    this.resolve?.(ok && v ? v : null);
    this.resolve = null;
  }
}

export const asker = new Ask();
export const ask = (title: string, placeholder = '', value = '') =>
  asker.ask(title, placeholder, value);

// ---------- a question with a few answers ----------

class Chooser {
  open = $state(false);
  title = $state('');
  text = $state('');
  answers = $state<string[]>([]);
  private resolve: ((i: number) => void) | null = null;

  ask(title: string, text: string, answers: string[]): Promise<number> {
    this.resolve?.(-1);
    Object.assign(this, { title, text, answers, open: true });
    return new Promise((r) => (this.resolve = r));
  }

  finish(i: number) {
    this.open = false;
    this.resolve?.(i);
    this.resolve = null;
  }
}

export const chooser = new Chooser();
/** Answers the number of the picked answer, or -1. The first one is the suggested one. */
export const choose = (title: string, text: string, ...answers: string[]) =>
  chooser.ask(title, text, answers);

// ---------- context menu ----------

export interface MenuItem {
  label: string;
  action?: () => void;
  submenu?: MenuItem[];
  danger?: boolean;
  separator?: boolean;
}

class Menu {
  open = $state(false);
  x = $state(0);
  y = $state(0);
  items = $state<MenuItem[]>([]);
  /** The song the menu is about, shown on top of it on phones. */
  track = $state<Track | null>(null);

  show(e: MouseEvent, items: MenuItem[], track: Track | null = null) {
    e.preventDefault();
    e.stopPropagation();
    this.items = items;
    this.track = track;
    this.x = e.clientX;
    this.y = e.clientY;
    this.open = true;
  }

  close() {
    this.open = false;
  }
}

export const menu = new Menu();

/** Playlists as the sidebar lists them. */
function inOrder(list: Playlist[]): Playlist[] {
  const { pinned, folders, rest } = arrange(list, looks.of);
  return [...pinned, ...folders.flatMap((f) => f.items), ...rest];
}

/** Adds songs to a playlist, and asks first when it already has some of them. */
export async function addToPlaylist(id: string, name: string, tracks: Track[]) {
  try {
    const before = await api.getPlaylistTracks(id);
    const twice = alreadyIn(before, tracks);
    let adding = tracks;
    if (twice.length) {
      const rest = tracks.filter((t) => !twice.includes(t));
      const what =
        tracks.length === 1
          ? `"${twice[0].title}" is already in ${name}.`
          : rest.length
            ? `${twice.length} of these ${tracks.length} songs are already in ${name}.`
            : `All ${tracks.length} songs are already in ${name}.`;
      const only = rest.length ? [`Add the other ${rest.length}`] : ["Don't add"];
      const pick = await choose('Already in the playlist', what, ...only, 'Add anyway');
      if (pick < 0 || (pick === 0 && !rest.length)) return;
      if (pick === 0) adding = rest;
    }
    await saveOnline(adding);
    await api.addToPlaylist(
      id,
      adding.map((t) => t.id),
    );
    await library.refreshPlaylists();
    toast(`Added to ${name}`, 'info', async () => {
      await api.setPlaylistTracks(
        id,
        before.map((t) => t.id),
      );
      await library.refreshPlaylists();
    });
  } catch (e) {
    toast(String(e), 'error');
  }
}

const open = (i: Item) =>
  nav.go({ name: 'item', source: i.source, kind: i.kind, id: i.id, title: i.title });

/** Opens the artist's page: the library's for own files, else the catalogue's. */
export async function goToArtist(t: Track) {
  const inLibrary = () => nav.go({ name: 'artist', artist: t.artist });
  if (t.source === 'local' || t.source === 'main') return inLibrary();
  const from = nav.route;
  try {
    const { items } = await api.catalogSearch(mainArtist(t.artist));
    // They went on to something else while this was looking.
    if (nav.route !== from) return;
    const found = pickArtist(items, t.artist);
    if (found) return open(found);
  } catch {
    // No internet: the songs in the library are still there.
  }
  if (library.artists.some((a) => a.name.toLowerCase() === t.artist.toLowerCase())) inLibrary();
  else toast(`Couldn't find a page for ${t.artist}`);
}

export async function goToAlbum(t: Track) {
  const artist = t.album_artist ?? t.artist;
  if (t.source === 'local' || t.source === 'main')
    return nav.go({ name: 'album', album: t.album, artist });
  const from = nav.route;
  try {
    const who = mainArtist(artist);
    let album = hasAlbum(t) ? t.album : '';
    if (!album) {
      // Songs from YouTube don't say which album they're on, but the catalogue does.
      const { tracks } = await api.catalogSearch(`${who} ${t.title}`);
      album = alreadyIn([t], tracks)[0]?.album ?? '';
    }
    const { items } = album ? await api.catalogSearch(`${who} ${album}`) : { items: [] };
    if (nav.route !== from) return;
    const found = pickAlbum(items, album, artist);
    if (found) return open(found);
  } catch (e) {
    return toast(String(e), 'error');
  }
  toast(`Couldn't find the album of "${t.title}"`);
}

/** Songs from sites often carry the site's name as their album. */
export const hasAlbum = (t: Track) =>
  !!t.album && !/^(youtube( music)?|soundcloud|bandcamp)$/i.test(t.album);

/** Standard actions for one or more tracks. */
export function trackMenu(tracks: Track[], extra: MenuItem[] = []): MenuItem[] {
  const one = tracks.length === 1 ? tracks[0] : null;
  const items: MenuItem[] = [
    { label: 'Play next', action: () => player.playNext(tracks) },
    { label: 'Add to queue', action: () => player.addToQueue(tracks) },
    {
      label: 'Add to playlist',
      submenu: [
        {
          label: 'New playlist…',
          action: async () => {
            const name = await ask('New playlist', 'Playlist name');
            if (!name) return;
            const p = await api.createPlaylist(name);
            await saveOnline(tracks);
            await api.addToPlaylist(
              p.id,
              tracks.map((t) => t.id),
            );
            await library.refreshPlaylists();
            toast(`Added to ${name}`);
          },
        },
        ...inOrder(library.playlists).map((p) => ({
          label: p.name,
          action: () => addToPlaylist(p.id, p.name, tracks),
        })),
      ],
    },
  ];
  if (one) {
    items.push({
      label: one.favorite ? 'Remove from favorites' : 'Add to favorites',
      action: () => library.toggleFavorite(one),
    });
  }
  const local = tracks.filter((t) => t.source === 'local');
  if (local.length) {
    items.push({
      label: local.length > 1 ? `Edit info for ${local.length} songs…` : 'Edit info…',
      action: () => tagEditor.open(local),
    });
  }
  if (one && !['radio', 'podcast'].includes(one.source) && !isLive(one)) {
    items.push({ separator: true, label: '' });
    if (one.source !== 'local' || one.album)
      items.push({ label: 'Go to album', action: () => goToAlbum(one) });
    if (one.artist) items.push({ label: 'Go to artist', action: () => goToArtist(one) });
  }
  const online = [...downloads.menu(tracks), ...ytdlpMenu(tracks)];
  if (online.length) items.push({ separator: true, label: '' }, ...online);
  if (extra.length) items.push({ separator: true, label: '' }, ...extra);
  return items;
}

// ---------- tag editor ----------

class TagEditorState {
  tracks = $state<Track[]>([]);
  open(tracks: Track[]) {
    this.tracks = tracks.slice();
  }
  close() {
    this.tracks = [];
  }
}

export const tagEditor = new TagEditorState();
