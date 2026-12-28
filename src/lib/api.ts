// Typed wrappers around the Rust commands, plus URL builders for the local media server.

import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export interface Track {
  id: string;
  source: string;
  uri: string;
  title: string;
  artist: string;
  album: string;
  album_artist: string | null;
  duration: number;
  track_number: number | null;
  disc_number: number | null;
  year: number | null;
  genre: string | null;
  art: string | null;
  date_added: number;
  play_count: number;
  last_played: number | null;
  favorite: boolean;
  extra: string | null;
  track_gain?: number | null;
  album_gain?: number | null;
}

/** A song as the watch gets it: uri, title, artist, seconds and cover. */
export interface WatchSong {
  u: string;
  t: string;
  a: string;
  d: number;
  c: string | null;
}

export interface WatchLibrary {
  mixes: { id: string; title: string; songs: WatchSong[] }[];
  playlists: { id: string; title: string; songs: WatchSong[] }[];
  favorites: WatchSong[];
}

/** Something that opens into more tracks: album, artist, playlist, podcast. */
export interface Item {
  id: string;
  kind: string;
  title: string;
  subtitle: string;
  art: string | null;
  source: string;
}

export interface Page {
  item: Item;
  tracks: Track[];
  items: Item[];
  description: string | null;
}

/** Lyrics in another language and in Latin letters, line by line. */
export interface Translated {
  from: string;
  lines: string[];
  latin: string[];
}

/** Why a song didn't play, and whether to load it again. */
export interface SongTrouble {
  playable: boolean;
  why: string;
  /** Nothing from the internet plays right now. */
  everything: boolean;
}

export interface BackgroundOptions {
  /** When closing the window leaves Melody playing in the tray. */
  close: 'playing' | 'always' | 'never';
  autostart: boolean;
}

export interface SearchResults {
  tracks: Track[];
  items: Item[];
}

export interface Server {
  id: string;
  kind: 'subsonic' | 'jellyfin' | 'plex' | 'webdav';
  name: string;
  url: string;
  username: string;
}

export interface Album {
  name: string;
  artist: string;
  year: number | null;
  track_count: number;
  art: string | null;
}

export interface Artist {
  name: string;
  album_count: number;
  track_count: number;
  art: string | null;
}

export interface Playlist {
  id: string;
  name: string;
  created_at: number;
  updated_at: number;
  track_count: number;
  /** The cover of its first song that has one. */
  art: string | null;
}

export interface Stats {
  tracks: number;
  albums: number;
  artists: number;
  total_duration: number;
  total_plays: number;
}

export interface Home {
  recently_added: Track[];
  recently_played: Track[];
  most_played: Track[];
  stats: Stats;
}

export interface ScanProgress {
  scanned: number;
  total: number;
  added: number;
  removed: number;
  errors: number;
  done: boolean;
}

export interface SyncNow {
  queue: Track[];
  index: number;
  position: number;
  playing: boolean;
  at?: number;
  /** Where `queue` starts in that device's whole queue. */
  start?: number;
  duration?: number;
  /** Missing from older versions, which only know play, pause and skip. */
  volume?: number | null;
  muted?: boolean;
  shuffle?: boolean;
  repeat?: 'off' | 'all' | 'one' | '';
  buffering?: boolean;
  /** The song was picked on its own, so songs like it follow by themselves. */
  alone?: boolean;
}

/** A button press for another device. */
export interface SyncControl {
  c:
    | ('toggle' | 'play' | 'pause' | 'next' | 'prev' | 'seek' | 'volume' | 'mute')
    | ('shuffle' | 'repeat' | 'jump' | 'remove' | 'move' | 'clear' | 'add' | 'add-next');
  /** Volume (0 to 1), position in seconds, or place in the queue. */
  v?: number;
  /** The new place, for `move`. */
  to?: number;
  /** Title of the queue song meant. */
  title?: string;
  tracks?: Track[];
}

export interface SyncPeer {
  id: string;
  name: string;
  online: boolean;
  last_sync: number | null;
  error: string | null;
  now: SyncNow | null;
  /** It's a main device: others may play its songs. */
  shares: boolean;
}

export interface SyncStatus {
  lan: {
    enabled: boolean;
    id: string;
    name: string;
    /** This is the main device, whose songs the paired ones may play. */
    sharing: boolean;
    /** The paired device this one plays from. */
    main: string | null;
    code: string | null;
    code_seconds: number;
    peers: SyncPeer[];
    nearby: { id: string; name: string }[];
  };
  drive: {
    /** This build has Melody's Google client, so signing in is possible. */
    available: boolean;
    signed_in: boolean;
    last_sync: number | null;
    error: string | null;
    busy: boolean;
    devices: { id: string; name: string; at: number; now: SyncNow | null }[];
  };
}

export interface LyricsChoice {
  id: number;
  title: string;
  artist: string;
  album: string;
  duration: number;
  synced: boolean;
  instrumental: boolean;
  preview: string;
}

export interface FoundLyrics {
  text: string;
  synced: boolean;
  source: string;
}

export interface ImportResult {
  playlist: Playlist;
  matched: number;
  missing: string[];
}

export interface ImportProgress {
  done: number;
  total: number;
}

export interface SmartRule {
  field: string;
  op: string;
  value: string;
}

export interface SmartRules {
  mode: 'all' | 'any';
  rules: SmartRule[];
  sort: string;
  limit: number;
}

export interface SmartPlaylist {
  id: string;
  name: string;
  rules: SmartRules;
}

/** Tag changes: a missing field is left alone, an empty string clears it. */
export interface TagEdit {
  title?: string;
  artist?: string;
  album?: string;
  album_artist?: string;
  genre?: string;
  year?: string;
  track_number?: string;
  disc_number?: string;
}

export interface Count {
  name: string;
  detail: string;
  plays: number;
  art: string | null;
}

/** A playlist that follows one on Spotify. */
export interface SpotifyLink {
  playlist: string;
  /** Its id on Spotify, or "liked". */
  spotify: string;
  name: string;
  /** Unix seconds of the last look. */
  checked: number;
  error: string | null;
  /** Without a Spotify sign-in only the first 100 songs can be read. */
  partial: boolean;
}

/** Whether the account's playlists come over by themselves, and how that goes. */
export interface SpotifyAuto {
  on: boolean;
  error: string | null;
}

/** The playlist being brought in from Spotify right now. */
export interface SpotifyProgress {
  done: number;
  total: number;
  name: string;
}

/** A speech model Melody can download and run itself. */
export interface SpeechModel {
  id: string;
  name: string;
  about: string;
  mb: number;
  ready: boolean;
}

/** The graphics card the built-in models can use. */
export interface SpeechGpu {
  /** Null when there is none. */
  name: string | null;
  /** Melody closed the last time it used the card, so it isn't used for now. */
  crashed: boolean;
}

export interface OllamaModel {
  name: string;
  /** Ollama says it can listen. */
  audio: boolean;
}

export interface SpeechJob {
  track: string;
  engine: 'melody' | 'ollama';
  model: string;
  address: string;
  language: string;
  gpu: boolean;
  /** Only listen: the result times other lyrics and isn't saved. */
  draft: boolean;
  /** Counts up with every job, to stop the right one. */
  number: number;
}

export interface SpotifyStatus {
  client_id: string;
  user: string | null;
  redirect: string;
}

export interface SpotifyDevice {
  id: string;
  name: string;
  kind: string;
  active: boolean;
  volume: number | null;
}

export interface SpotifyState {
  playing: boolean;
  position: number;
  track: Track | null;
  device: SpotifyDevice | null;
  shuffle: boolean;
  repeat: string;
}

export interface Recap {
  plays: number;
  seconds: number;
  tracks: number;
  artists: number;
  top_tracks: [Track, number][];
  top_artists: Count[];
  top_albums: Count[];
  top_genres: Count[];
  by_hour: number[];
  first_play: number | null;
}

/** Songs that play in another app (Spotify), so they can't join Melody's queue. */
export const isExternal = (t?: Track | null) => t?.source === 'spotify';

/** What the Android media notification shows. */
export interface PhoneNowPlaying {
  title: string;
  artist: string;
  playing: boolean;
  favorite?: boolean;
  shuffle?: boolean;
  karaoke?: boolean;
  stop?: boolean;
  /** A cover address the phone can load (https or Melody's local server). */
  art?: string | null;
  /** Seconds. */
  duration?: number;
  position?: number;
}

export const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
/** The Android app: no yt-dlp, Discord, mini player or folder picker. */
export const isPhone =
  (isTauri && typeof navigator !== 'undefined' && /Android/i.test(navigator.userAgent)) ||
  // `npm run dev`, then /?phone: the Android app's screens in a browser.
  (import.meta.env.DEV && !isTauri && globalThis.location?.search === '?phone');

let mock: ((cmd: string, args: Record<string, unknown>) => unknown) | null = null;

/** Lets the app run in a normal browser (for UI development and tests) with fake data. */
export function setMock(fn: typeof mock) {
  mock = fn;
}

function call<T>(cmd: string, args: Record<string, unknown> = {}): Promise<T> {
  if (!isTauri && mock) return Promise.resolve(mock(cmd, args) as T);
  return invoke<T>(cmd, args);
}

/** Sends raw bytes, with the details as JSON in the "job" header. */
function callRaw<T>(cmd: string, body: ArrayBuffer, job: unknown): Promise<T> {
  if (!isTauri && mock) return Promise.resolve(mock(cmd, job as Record<string, unknown>) as T);
  return invoke<T>(cmd, body, { headers: { job: encodeURIComponent(JSON.stringify(job)) } });
}

export function onEvent<T>(name: string, cb: (payload: T) => void): Promise<UnlistenFn> {
  if (!isTauri) return Promise.resolve(() => {});
  return listen<T>(name, (e) => cb(e.payload));
}

let server = { port: 0, token: '' };

export async function initServer() {
  if (isTauri) server = await call<{ port: number; token: string }>('server_info');
}

const base = () => `http://127.0.0.1:${server.port}`;

/** The URL the audio element should play for a track. */
let loads = 0;

/** The address the player gets a song from; new each time, so one load stays one file. */
export function streamUrl(t: Track): string {
  if (!isTauri) return t.uri;
  const tok = `&t=${server.token}`;
  if (t.source === 'local') return `${base()}/file?path=${encodeURIComponent(t.uri)}${tok}`;
  // Plain web URLs go through the proxy (for CORS); logical ones (subsonic://…) get resolved.
  const route = /^https?:/.test(t.uri) ? 'proxy?url' : 'stream?uri';
  return `${base()}/${route}=${encodeURIComponent(t.uri)}${tok}&n=${Date.now()}-${++loads}`;
}

export function artUrl(art: string | null | undefined): string | null {
  if (!art) return null;
  if (/^(https:|data:|blob:)/.test(art)) return art;
  if (!isTauri) return null;
  if (art.startsWith('http:'))
    return `${base()}/proxy?url=${encodeURIComponent(art)}&t=${server.token}`;
  if (art.includes('://')) return `${base()}/img?uri=${encodeURIComponent(art)}&t=${server.token}`;
  return `${base()}/art/${encodeURIComponent(art)}`;
}

export const isLive = (t: Track | null | undefined) =>
  t?.source === 'radio' || (t?.extra === 'live' && isYtdlp(t));

/** Songs that yt-dlp finds the audio for: YouTube, YouTube Music, Bandcamp… */
export const isYtdlp = (t: Track | null | undefined) =>
  !!t &&
  (t.uri.startsWith('youtube:') || t.uri.startsWith('ytdlp://') || t.uri.startsWith('find:'));

/** Songs whose audio comes from YouTube, the only ones that can be downloaded. Those once
 *  saved from SoundCloud are looked up there too. */
export const fromYoutube = (t: Track) =>
  /^(youtube:|find:|ytdlp:\/\/https?:\/\/([a-z0-9-]+\.)*soundcloud\.com\/)/i.test(t.uri);

/** A song from the search catalogue; the best recording is found when it's played. */
export const isCatalog = (t: Track | null | undefined) => !!t && t.uri.startsWith('find:');

/** What Settings shows about the song cache. */
export interface CacheInfo {
  enabled: boolean;
  limit_mb: number;
  used_bytes: number;
  songs: number;
}

/** What Settings shows about yt-dlp. */
export interface YtdlpStatus {
  path: string | null;
  version: string | null;
  js_runtime: string | null;
  ffmpeg: boolean;
  managed: boolean;
  can_install: boolean;
  installing: boolean;
}

/** What Discord shows as "Listening to". */
export interface DiscordPresence {
  title: string;
  artist: string;
  album: string;
  art: string | null;
  playing: boolean;
  position: number;
  duration: number;
  live: boolean;
  url: string | null;
  url_label: string | null;
}

/** What the updater found on GitHub. */
export interface UpdateInfo {
  current: string;
  latest: string;
  available: boolean;
  notes: string;
  url: string;
  can_install: boolean;
  size: number;
}

/** Where yt-dlp can search. */

export const api = {
  getFolders: () => call<string[]>('get_folders'),
  addFolder: (path: string) => call<void>('add_folder', { path }),
  removeFolder: (path: string) => call<void>('remove_folder', { path }),
  scanLibrary: () => call<ScanProgress>('scan_library'),

  getTracks: () => call<Track[]>('get_tracks'),
  getTrack: (id: string) => call<Track | null>('get_track', { id }),
  search: (query: string) => call<Track[]>('search', { query }),
  getAlbums: () => call<Album[]>('get_albums'),
  getAlbumTracks: (album: string, artist: string) =>
    call<Track[]>('get_album_tracks', { album, artist }),
  getArtists: () => call<Artist[]>('get_artists'),
  getArtistTracks: (artist: string) => call<Track[]>('get_artist_tracks', { artist }),
  getHome: () => call<Home>('get_home'),
  newReleases: () => call<Item[]>('new_releases'),
  /** How playlists look, as [playlist id, JSON]. */
  getLooks: () => call<[string, string][]>('get_looks'),
  setLook: (id: string, look: string) => call<void>('set_look', { id, look }),
  translateLyrics: (lines: string[], to: string) =>
    call<Translated>('translate_lyrics', { lines, to }),
  /** Answers whether the phone is on mobile data. */
  setDataSaver: (on: boolean) => call<boolean>('set_data_saver', { on }),
  traySong: (song: string, playing: boolean) => call<void>('tray_song', { song, playing }),
  backgroundOptions: () => call<BackgroundOptions>('background_options'),
  setBackgroundOptions: (options: BackgroundOptions) =>
    call<void>('set_background_options', { options }),
  /** The player hears button presses from now on. */
  playerReady: () => call<void>('player_ready'),
  phoneCarLibrary: (json: string) => call<void>('phone_car_library', { json }),
  /** The songs a watch can play by itself. */
  phoneWatchLibrary: (library: WatchLibrary) => call<void>('phone_watch_library', { library }),
  /** A song that was found on the watch, as a track that can be saved here. */
  trackFromWatch: (song: WatchSong) => call<Track>('track_from_watch', { song }),
  /** Whether the car may open Melody; `ask` shows the phone's setting for it. */
  phoneCarStart: (ask: boolean) => call<boolean>('phone_car_start', { ask }),
  getFavorites: () => call<Track[]>('get_favorites'),
  setFavorite: (id: string, favorite: boolean) => call<void>('set_favorite', { id, favorite }),
  recordPlay: (track: Track) => call<void>('record_track_play', { track }),
  importTracks: (tracks: Track[]) => call<void>('import_tracks', { tracks }),

  podcastSubscriptions: () => call<Item[]>('podcast_subscriptions'),
  podcastSubscribe: (item: Item) => call<void>('podcast_subscribe', { item }),
  podcastUnsubscribe: (url: string) => call<void>('podcast_unsubscribe', { url }),

  getServers: () => call<Server[]>('get_servers'),
  connectServer: (kind: string, name: string, url: string, username: string, password: string) =>
    call<Server>('connect_server', { kind, name, url, username, password }),
  removeServer: (id: string) => call<void>('remove_server', { id }),
  serverAlbums: (id: string, list: string, offset = 0) =>
    call<Item[]>('server_albums', { id, list, offset }),
  serverArtists: (id: string) => call<Item[]>('server_artists', { id }),
  serverPlaylists: (id: string) => call<Item[]>('server_playlists', { id }),
  serverSearch: (id: string, query: string) => call<SearchResults>('server_search', { id, query }),

  openItem: (source: string, kind: string, id: string) =>
    call<Page>('open_item', { source, kind, id }),

  somafm: () => call<Track[]>('somafm_channels'),
  openLink: (url: string) => call<Track[]>('open_link', { url }),
  importPlaylistFile: (path: string) => call<ImportResult>('import_playlist_file', { path }),
  importPlaylistText: (name: string, text: string) =>
    call<ImportResult>('import_playlist_text', { name, text }),
  exportPlaylist: (id: string, path: string) => call<void>('export_playlist', { id, path }),

  listenbrainzUser: () => call<string>('listenbrainz_user'),
  setListenbrainzToken: (token: string) => call<string>('set_listenbrainz_token', { token }),
  nowPlaying: (track: Track) => call<void>('now_playing', { track }),
  getSmartPlaylists: () => call<SmartPlaylist[]>('get_smart_playlists'),
  saveSmartPlaylist: (playlist: SmartPlaylist) =>
    call<SmartPlaylist>('save_smart_playlist', { playlist }),
  deleteSmartPlaylist: (id: string) => call<void>('delete_smart_playlist', { id }),
  smartTracks: (rules: SmartRules) => call<Track[]>('smart_tracks', { rules }),
  findDuplicates: () => call<Track[][]>('find_duplicates'),
  removeFromLibrary: (ids: string[]) => call<void>('remove_from_library', { ids }),
  editTags: (ids: string[], edit: TagEdit) => call<Track[]>('edit_tags', { ids, edit }),

  phoneNowPlaying: (now: PhoneNowPlaying) => call<void>('phone_now_playing', { now }),
  phoneMusicAccess: () => call<boolean>('phone_music_access'),
  discordUpdate: (presence: DiscordPresence | null) => call<void>('discord_update', { presence }),
  discordAppId: () => call<string>('get_discord_app_id'),
  setDiscordAppId: (id: string) => call<void>('set_discord_app_id', { id }),
  updateCheck: () => call<UpdateInfo>('update_check'),
  updateInstall: () => call<string | null>('update_install'),
  ytdlpStatus: () => call<YtdlpStatus>('ytdlp_status'),
  ytdlpInstall: () => call<YtdlpStatus>('ytdlp_install'),
  ytdlpUpdate: () => call<string>('ytdlp_update'),
  ytdlpSetPath: (path: string) => call<YtdlpStatus>('ytdlp_set_path', { path }),
  ytdlpOpen: (url: string) => call<Track[]>('ytdlp_open', { url }),
  ytdlpRadio: (uri: string) => call<Track[]>('ytdlp_radio', { uri }),
  /** Gets another address for a song that didn't play; `again` also another recording. */
  songFailed: (uri: string, again: boolean) => call<SongTrouble>('song_failed', { uri, again }),
  ytdlpCheck: (uri: string) => call<void>('ytdlp_check', { uri }),
  ytdlpPrefetch: (uris: string[]) => call<void>('ytdlp_prefetch', { uris }),
  catalogSearch: (query: string) => call<SearchResults>('catalog_search', { query }),
  importSpotifyLink: (link: string, into: string | null = null) =>
    call<ImportResult>('import_spotify_link', { link, into }),
  spotifyLinks: () => call<SpotifyLink[]>('spotify_links'),
  spotifyUnlink: (playlist: string) => call<void>('spotify_unlink', { playlist }),
  /** Brings linked playlists (or one) up to date; answers how many changed. */
  spotifySync: (playlist: string | null = null) => call<number>('spotify_sync', { playlist }),
  cacheInfo: () => call<CacheInfo>('cache_info'),
  setCache: (enabled: boolean, limitMb: number) =>
    call<void>('set_cache', { settings: { enabled, limit_mb: limitMb } }),
  clearCache: () => call<void>('clear_cache'),
  downloads: () => call<{ tracks: Track[]; bytes: number }>('downloads'),
  /** Answers when the song is there; 'song-download' events tell how far it is. */
  downloadSong: (track: Track) => call<void>('download_song', { track }),
  downloadsLeft: (left: number) => call<void>('downloads_left', { left }),
  stopDownload: (uri: string) => call<void>('stop_download', { uri }),
  removeDownloads: (uris: string[]) => call<void>('remove_downloads', { uris }),
  ytdlpDownload: (track: Track) => call<Track>('ytdlp_download', { track }),
  downloadDir: () => call<string>('get_download_dir'),
  setDownloadDir: (path: string) => call<void>('set_download_dir', { path }),
  youtubeLink: (url: string) => call<Track>('youtube_link', { url }),
  spotifyAuto: () => call<SpotifyAuto>('spotify_auto'),
  setSpotifyAuto: (on: boolean) => call<void>('set_spotify_auto', { on }),
  spotifyStatus: () => call<SpotifyStatus>('spotify_status'),
  spotifyLogin: (clientId: string) => call<string>('spotify_login', { clientId }),
  spotifyLogout: () => call<void>('spotify_logout'),
  spotifyPlaylists: () => call<Item[]>('spotify_playlists'),
  spotifyPlaylistTracks: (id: string) => call<Track[]>('spotify_playlist_tracks', { id }),
  spotifyLiked: () => call<Track[]>('spotify_liked'),
  spotifySearch: (query: string) => call<Track[]>('spotify_search', { query }),
  spotifyDevices: () => call<SpotifyDevice[]>('spotify_devices'),
  spotifyState: () => call<SpotifyState | null>('spotify_state'),
  spotifyPlay: (uris: string[], offset: number, device?: string) =>
    call<void>('spotify_play', { uris, offset, device }),
  spotifyCmd: (cmd: string, value?: number, device?: string) =>
    call<void>('spotify_cmd', { cmd, value, device }),
  embedUrl: (q: string) => `${base()}/embed?${q}`,

  getRecap: (since: number, until: number, utcOffset: number) =>
    call<Recap>('get_recap', { since, until, utcOffset }),
  /** Songs with the mood of `seed`, and of `anchor`, the song that was picked. */
  autoDj: (ask: { seed: Track; anchor: Track | null; queue: Track[]; skipped: string[] }) =>
    call<Track[]>('auto_dj', { ask }),
  remoteStart: () => call<string>('remote_start'),
  remoteStop: () => call<void>('remote_stop'),
  remoteStatus: () => call<string | null>('remote_status'),
  remoteUpdate: (now: Record<string, unknown>) => call<void>('remote_update', { now }),

  getPlaylists: () => call<Playlist[]>('get_playlists'),
  createPlaylist: (name: string) => call<Playlist>('create_playlist', { name }),
  renamePlaylist: (id: string, name: string) => call<void>('rename_playlist', { id, name }),
  deletePlaylist: (id: string) => call<void>('delete_playlist', { id }),
  getPlaylistTracks: (id: string) => call<Track[]>('get_playlist_tracks', { id }),
  setPlaylistTracks: (id: string, trackIds: string[]) =>
    call<void>('set_playlist_tracks', { id, trackIds }),
  addToPlaylist: (id: string, trackIds: string[]) =>
    call<void>('add_to_playlist', { id, trackIds }),

  getLyrics: (track: Track, online: boolean) =>
    call<FoundLyrics | null>('get_lyrics', { track, online }),
  saveLyrics: (trackId: string, text: string) => call<void>('save_lyrics', { trackId, text }),
  deleteSavedLyrics: (trackId: string) => call<void>('delete_saved_lyrics', { trackId }),
  speechModels: () => call<SpeechModel[]>('speech_models'),
  speechGpu: (again: boolean) => call<SpeechGpu>('speech_gpu', { again }),
  speechDownload: (id: string) => call<void>('speech_download', { id }),
  speechStopDownload: () => call<void>('speech_stop_download'),
  speechDelete: (id: string) => call<void>('speech_delete', { id }),
  ollamaModels: (address: string) => call<OllamaModel[]>('ollama_models', { address }),
  makeLyrics: (samples: ArrayBuffer, job: SpeechJob) =>
    callRaw<FoundLyrics>('make_lyrics', samples, job),
  stopLyrics: (number: number) => call<void>('stop_lyrics', { number }),
  lyricsChoices: (query: string, duration: number) =>
    call<LyricsChoice[]>('lyrics_choices', { query, duration }),
  chooseLyrics: (trackId: string, id: number) =>
    call<FoundLyrics>('choose_lyrics', { trackId, id }),
  syncStatus: () => call<SyncStatus>('sync_status'),
  syncSetLan: (on: boolean) => call<void>('sync_set_lan', { on }),
  syncShare: (on: boolean) => call<void>('sync_share', { on }),
  syncMain: (peerId: string | null) => call<void>('sync_main', { peerId }),
  syncSetName: (name: string) => call<void>('sync_set_name', { name }),
  syncSetNow: (now: SyncNow | null) => call<void>('sync_set_now', { now }),
  syncPairCode: () => call<string>('sync_pair_code'),
  syncPair: (peerId: string, code: string) => call<string>('sync_pair', { peerId, code }),
  syncUnpair: (peerId: string) => call<void>('sync_unpair', { peerId }),
  syncNow: () => call<void>('sync_now'),
  syncPlayOn: (peerId: string, now: SyncNow) => call<void>('sync_play_on', { peerId, now }),
  syncTake: (peerId: string) => call<SyncNow | null>('sync_take', { peerId }),
  syncControl: (peerId: string, control: SyncControl) =>
    call<void>('sync_control', { peerId, control }),
  /** Android's media volume (0 to 1), after setting it if given; null elsewhere. */
  phoneVolume: (set?: number) => call<number | null>('phone_volume', { set: set ?? null }),
  driveSignIn: () => call<void>('drive_sign_in'),
  keepAwake: (on: boolean) => call<void>('keep_awake', { on }),
  driveSignOut: () => call<void>('drive_sign_out'),
  driveSync: () => call<void>('drive_sync'),
  lyricsQuery: (title: string, artist: string) => call<string>('lyrics_query', { title, artist }),
};

export async function pickFolder(title = 'Add a music folder'): Promise<string | null> {
  if (!isTauri) return null;
  const { open } = await import('@tauri-apps/plugin-dialog');
  const r = await open({ directory: true, multiple: false, title });
  return typeof r === 'string' ? r : null;
}

/** Lets the user pick a program file (for a yt-dlp they installed themselves). */
export async function pickProgram(): Promise<string | null> {
  if (!isTauri) return null;
  const { open } = await import('@tauri-apps/plugin-dialog');
  const r = await open({ directory: false, multiple: false, title: 'Choose yt-dlp' });
  return typeof r === 'string' ? r : null;
}

export async function pickPlaylistFile(): Promise<string | null> {
  if (!isTauri) return null;
  const { open } = await import('@tauri-apps/plugin-dialog');
  const r = await open({
    multiple: false,
    title: 'Import a playlist',
    filters: [
      {
        name: 'Playlists',
        extensions: ['m3u', 'm3u8', 'pls', 'xspf', 'xml', 'csv', 'txt', 'tsv'],
      },
    ],
  });
  return typeof r === 'string' ? r : null;
}

export async function pickSavePath(defaultPath: string): Promise<string | null> {
  if (!isTauri) return null;
  const { save } = await import('@tauri-apps/plugin-dialog');
  return save({ defaultPath, filters: [{ name: 'M3U playlist', extensions: ['m3u8'] }] });
}

/** Opens the system file manager with the file selected. */
export async function revealFile(path: string) {
  if (!isTauri) return;
  const { revealItemInDir } = await import('@tauri-apps/plugin-opener');
  await revealItemInDir(path);
}
