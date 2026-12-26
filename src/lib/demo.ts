// Demo data for running the UI in a normal browser (`npm run dev`), without Tauri.
// Songs are short synthesized tunes so playback, seeking and lyrics can be tried.

import { setMock, type SyncNow, type Track } from './api';

function tune(seconds: number, notes: number[], bpm: number): string {
  const rate = 22050;
  const n = rate * seconds;
  const buf = new ArrayBuffer(44 + n * 2);
  const v = new DataView(buf);
  const w = (o: number, s: string) => [...s].forEach((c, i) => v.setUint8(o + i, c.charCodeAt(0)));
  w(0, 'RIFF');
  v.setUint32(4, 36 + n * 2, true);
  w(8, 'WAVEfmt ');
  v.setUint32(16, 16, true);
  v.setUint16(20, 1, true);
  v.setUint16(22, 1, true);
  v.setUint32(24, rate, true);
  v.setUint32(28, rate * 2, true);
  v.setUint16(32, 2, true);
  v.setUint16(34, 16, true);
  w(36, 'data');
  v.setUint32(40, n * 2, true);
  const beat = (60 / bpm) * rate;
  for (let i = 0; i < n; i++) {
    const k = Math.floor(i / beat);
    const f = 220 * 2 ** (notes[k % notes.length] / 12);
    const env = Math.exp(-((i % beat) / beat) * 3);
    const s =
      Math.sin((2 * Math.PI * f * i) / rate) * 0.5 + Math.sin((4 * Math.PI * f * i) / rate) * 0.15;
    v.setInt16(44 + i * 2, s * env * 9000, true);
  }
  return URL.createObjectURL(new Blob([buf], { type: 'audio/wav' }));
}

function art(h: number, label: string): string {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 300 300"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="hsl(${h} 90% 55%)"/><stop offset="1" stop-color="hsl(${h + 70} 80% 25%)"/></linearGradient></defs><rect width="300" height="300" fill="url(#g)"/><circle cx="150" cy="150" r="80" fill="none" stroke="white" stroke-opacity=".5" stroke-width="6"/><text x="150" y="165" font-family="sans-serif" font-size="44" font-weight="700" fill="white" text-anchor="middle">${label}</text></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

const LYRICS: Record<string, string> = {
  d1: `[00:00.50]<00:00.50,00:01.20>[c:#00d9ff][a:glow]Neon<00:01.20,00:02.00>lights<00:02.00,00:02.60>on<00:02.60,00:03.40>the<00:03.40,00:04.50>water
[00:05.00]<00:05.00,00:05.60>Every<00:05.60,00:06.30>letter<00:06.30,00:07.40>[c:#ff2d95][a:bounce]bouncing<00:07.40,00:08.50>in
[00:09.00]<00:09.00,00:09.80>We<00:09.80,00:10.60>[a:wave]ride<00:10.60,00:11.20>the<00:11.20,00:12.80>[c:#ffd700][a:wave]wavelength
[00:13.20]<00:13.20,00:14.00>Till<00:14.00,00:14.60>the<00:14.60,00:15.40>night<00:15.40,00:16.80>[a:shake]shakes
[00:17.20]<00:17.20,00:18.20>[c:#00ff88][a:scale]Pop<00:18.20,00:19.00>goes<00:19.00,00:19.60>the<00:19.60,00:21.00>[a:flip]chorus
[00:21.50]<00:21.50,00:22.40>[a:gradient]Colours<00:22.40,00:23.20>all<00:23.20,00:24.50>[a:gradient]around
[00:25.00]<00:25.00,00:26.00>[a:pulse]Melody<00:26.00,00:28.50>[c:#00d9ff][a:glow]forever`,
  d2: `[00:01.00]Plain LRC files work too
[00:05.00]Each line lights up letter by letter
[00:09.00]With timings guessed from the line length
[00:13.00]Click any line to jump right to it
[00:17.00]Or press L to close this view
[00:21.00]And keep listening`,
  // Nobody styled these: Melody picks the words that stand out.
  d4: `[00:00.50]Walking home beneath the stars
[00:03.50]You set my heart on fire
[00:07.00]And we go dancing in the rain
[00:10.50]
[00:14.50]So hold on to the night
[00:18.00]Till the ocean meets the sky
[00:21.50]No more tears, just one more song`,
  d5: `[00:00.50]يا حبيبي الليل طويل
[00:04.50]وقلبي معك في كل مكان
[00:08.50]والقمر فوق البحر`,
  // Right-to-left scripts work too.
  d3: `[00:01.00]أهلاً بك في ميلودي
[00:05.00]الكلمات تظهر من اليمين إلى اليسار
[00:09.00]وكل كلمة تضيء عندما تُغنّى
[00:13.00]اضغط على أي سطر للانتقال إليه`,
};

export function installDemo() {
  const downloaded: Track[] = [];
  const imported: Track[] = [];
  const albums = [
    { album: 'Neon Waves', artist: 'Demo Synths', h: 190, year: 2025 },
    { album: 'Quiet Hours', artist: 'The Placeholders', h: 300, year: 2023 },
  ];
  const titles = [
    ['Wavelength', 'Night Drive', 'Static Bloom'],
    ['Plain Text', 'Slow Morning', 'Last Train'],
  ];
  const scales = [
    [0, 3, 7, 10, 12, 10, 7, 3],
    [0, 4, 7, 11, 12, 7, 4, 2],
  ];
  let id = 0;
  const few: Track[] = albums.flatMap((a, ai) =>
    titles[ai].map((title, ti) => ({
      id: `d${++id}`,
      source: 'local',
      uri: tune(
        30,
        scales[ai].map((n) => n + ti * 2),
        120 + ti * 20,
      ),
      title,
      artist: a.artist,
      album: a.album,
      album_artist: null,
      duration: 30,
      track_number: ti + 1,
      disc_number: 1,
      year: a.year,
      genre: 'Electronic',
      art: art(
        a.h,
        a.album
          .split(' ')
          .map((w) => w[0])
          .join(''),
      ),
      date_added: Date.now() / 1000 - id * 1000,
      play_count: 6 - id,
      last_played: Date.now() / 1000 - id * 500,
      favorite: id === 1,
      extra: null,
    })),
  ); // ?songs=5000 fills the library, to see how long lists behave.
  const many = Number(new URLSearchParams(location.search).get('songs')) || 0;
  const tracks: Track[] = many
    ? Array.from({ length: many }, (_, i) => ({
        ...few[i % few.length],
        id: `m${i}`,
        title: `Song ${i + 1}`,
        artist: `Artist ${(i % 300) + 1}`,
      }))
    : few;

  // The paired phone; with ?remote it is playing.
  let remote: SyncNow = {
    queue: tracks.slice(0, 5),
    index: 1,
    position: 12,
    playing: location.search.includes('remote'),
    start: 0,
    duration: 0,
    volume: 0.6,
    muted: false,
    shuffle: false,
    repeat: 'off',
  };
  let spotifyAuto = true;
  const speechReady = new Set(['small']);
  let remoteAt = Date.now();
  const peerNow = (): SyncNow => ({
    ...remote,
    queue: remote.queue.slice(),
    position: remote.position + (remote.playing ? (Date.now() - remoteAt) / 1000 : 0),
  });
  const playlists: { id: string; name: string; ids: string[] }[] = [
    { id: 'p1', name: 'Demo mix', ids: ['d1', 'd4', 'd2'] },
  ];
  const saved: Record<string, string> = {};
  let lbUser = '';
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const smart: any[] = [];
  const albumList = () =>
    albums.map((a) => ({
      name: a.album,
      artist: a.artist,
      year: a.year,
      track_count: 3,
      art: tracks.find((t) => t.album === a.album)!.art,
    }));

  // Online sources (fake): radio stations, podcasts, and a server.
  const online = (
    source: string,
    n: number,
    title: string,
    artist: string,
    extra: Partial<Track> = {},
  ): Track => ({
    ...tracks[n % tracks.length],
    id: `${source}${n}`,
    source,
    title,
    artist,
    favorite: false,
    ...extra,
  });
  const stations = [
    ['Neon Jazz FM', 'Germany · jazz, smooth jazz'],
    ['Lofi Lounge', 'Netherlands · lofi, chillout'],
    ['City Talk 24', 'United Kingdom · news, talk'],
    ['Synth City Radio', 'United States · electronic, synthwave'],
  ].map(([t, a], i) =>
    online('radio', i, t, a, { duration: 0, album: 'MP3 128 kbps', art: art(40 + i * 70, '📻') }),
  );
  const pods = [
    {
      id: 'https://feeds.example/history',
      kind: 'podcast',
      title: 'Tiny History',
      subtitle: 'Demo Network',
      art: art(20, 'TH'),
      source: 'podcast',
    },
    {
      id: 'https://feeds.example/code',
      kind: 'podcast',
      title: 'Code & Coffee',
      subtitle: 'Two Devs',
      art: art(160, 'CC'),
      source: 'podcast',
    },
    {
      id: 'https://feeds.example/sound',
      kind: 'podcast',
      title: 'Sound Design Weekly',
      subtitle: 'Studio B',
      art: art(260, 'SD'),
      source: 'podcast',
    },
  ];
  const subs: typeof pods = [];
  let remoteUrl: string | null = null;
  const ytVideos = [
    ['jNQXAC9IVRw', 'Me at the zoo', 'jawed', 19],
    ['aqz-KE-bpKQ', 'Big Buck Bunny', 'Blender', 635],
    ['eRsGyueVLvQ', 'Sintel', 'Blender', 888],
    ['R6MlUcmOul8', 'Tears of Steel', 'Blender', 734],
  ].map(([id, title, artist, duration]) => ({
    ...tracks[0],
    id: `yt-${id}`,
    source: 'youtube',
    uri: `youtube:${id}`,
    title: title as string,
    artist: artist as string,
    album: 'YouTube',
    favorite: false,
    duration: duration as number,
    art: `https://i.ytimg.com/vi/${id}/hqdefault.jpg`,
  }));
  const scTracks = tracks.slice(0, 6).map((t, i) => ({
    ...t,
    id: `sc-${i}`,
    source: 'soundcloud',
    uri: `ytdlp://https://soundcloud.com/demo/track-${i}`,
    album: 'SoundCloud',
  }));
  const spTracks = tracks.slice(0, 8).map((t, i) => ({
    ...t,
    id: `sp-${i}`,
    source: 'spotify',
    uri: `spotify:track:demo${i}`,
  }));
  const servers = [
    {
      id: 'sub-demo',
      kind: 'subsonic',
      name: 'Home Navidrome',
      url: 'https://music.example',
      username: 'kareem',
    },
  ];
  const serverAlbums = albums.map((a, i) => ({
    id: `al${i}`,
    kind: 'album',
    title: a.album,
    subtitle: a.artist,
    art: tracks[i * 3].art,
    source: 'sub-demo',
  }));

  const looks = new Map<string, string>();
  let background = { close: 'playing', autostart: false };

  let demoRole: { sharing: boolean; main: string | null } = { sharing: false, main: null };
  setMock((cmd, args) => {
    const a = args as Record<string, any>; // eslint-disable-line @typescript-eslint/no-explicit-any
    switch (cmd) {
      case 'sync_share':
        demoRole = { sharing: a.on, main: null };
        return null;
      case 'sync_main':
        demoRole = { sharing: false, main: a.peerId };
        return null;
      case 'sync_status':
        return {
          lan: {
            enabled: true,
            id: 'demo',
            name: 'Living room PC',
            sharing: demoRole.sharing,
            main: demoRole.main,
            code: '482913',
            code_seconds: 240,
            peers: [
              {
                id: 'phone',
                name: 'Galaxy A56',
                online: true,
                last_sync: Math.floor(Date.now() / 1000) - 20,
                error: null,
                now: peerNow(),
                shares: true,
              },
            ],
            nearby: [{ id: 'laptop', name: 'Work laptop' }],
          },
          drive: {
            available: true,
            signed_in: false,
            last_sync: null,
            error: null,
            busy: false,
            devices: [],
          },
        };
      case 'get_tracks':
        return tracks.slice();
      case 'get_track':
        return tracks.find((t) => t.id === a.id) ?? null;
      case 'search':
        return tracks.filter((t) =>
          `${t.title} ${t.artist} ${t.album}`.toLowerCase().includes(String(a.query).toLowerCase()),
        );
      case 'get_albums':
        return albumList();
      case 'get_album_tracks':
        return tracks.filter((t) => t.album === a.album);
      case 'get_artists':
        return albums.map((x) => ({
          name: x.artist,
          album_count: 1,
          track_count: 3,
          art: albumList().find((l) => l.artist === x.artist)!.art,
        }));
      case 'get_artist_tracks':
        return tracks.filter((t) => t.artist === a.artist);
      case 'get_home':
        return {
          recently_added: tracks.slice(),
          recently_played: tracks.slice(0, 4),
          most_played: tracks.slice().sort((x, y) => y.play_count - x.play_count),
          stats: { tracks: 6, albums: 2, artists: 2, total_duration: 180, total_plays: 15 },
        };
      case 'get_favorites':
        return tracks.filter((t) => t.favorite);
      case 'set_favorite':
        tracks.forEach((t) => t.id === a.id && (t.favorite = !!a.favorite));
        return null;
      case 'record_play':
        tracks.forEach((t) => t.id === a.id && t.play_count++);
        return null;
      case 'get_playlists':
        return playlists.map((p) => ({
          id: p.id,
          name: p.name,
          created_at: 0,
          updated_at: 0,
          track_count: p.ids.length,
        }));
      case 'create_playlist': {
        const p = { id: `p${playlists.length + 1}`, name: a.name, ids: [] as string[] };
        playlists.push(p);
        return { id: p.id, name: p.name, created_at: 0, updated_at: 0, track_count: 0 };
      }
      case 'rename_playlist':
        playlists.forEach((p) => p.id === a.id && (p.name = a.name));
        return null;
      case 'delete_playlist':
        playlists.splice(
          playlists.findIndex((p) => p.id === a.id),
          1,
        );
        return null;
      case 'get_playlist_tracks':
        return (playlists.find((p) => p.id === a.id)?.ids ?? []).map((i) =>
          [...tracks, ...imported].find((t) => t.id === i)!,
        );
      case 'set_playlist_tracks':
        playlists.forEach((p) => p.id === a.id && (p.ids = [...a.trackIds]));
        return null;
      case 'add_to_playlist':
        playlists.forEach((p) => p.id === a.id && p.ids.push(...a.trackIds));
        return null;
      case 'get_lyrics': {
        const id = a.track?.id ?? a.trackId;
        const text = saved[id] ?? LYRICS[id];
        return text
          ? { text, synced: text.includes('[0'), source: saved[id] ? 'saved' : 'demo' }
          : null;
      }
      case 'save_lyrics':
        saved[a.trackId] = a.text;
        return null;
      case 'delete_saved_lyrics':
        delete saved[a.trackId];
        return null;
      case 'speech_models':
        return [
          { id: 'base', name: 'Small download', about: 'Quick, but misses many words', mb: 60 },
          { id: 'small', name: 'Balanced', about: 'Good for clear singing', mb: 190 },
          {
            id: 'turbo',
            name: 'Best',
            about: 'Best with singing and with Arabic, Hebrew and other languages; slower',
            mb: 574,
          },
        ].map((m) => ({ ...m, ready: speechReady.has(m.id) }));
      case 'speech_gpu':
        return { name: 'NVIDIA GeForce RTX 3060', crashed: false };
      case 'speech_download':
        speechReady.add(a.id);
        return null;
      case 'speech_delete':
        speechReady.delete(a.id);
        return null;
      case 'speech_stop_download':
      case 'stop_lyrics':
        return null;
      case 'ollama_models':
        return [
          { name: 'gemma4:e2b', audio: true },
          { name: 'llama3.2:3b', audio: false },
        ];
      case 'make_lyrics':
        if (a.draft) return { text: LYRICS[a.track] ?? '', synced: true, source: '' };
        saved[a.track] = '[00:01.00]<00:01.00,00:01.60>Heard <00:01.60,00:02.40>words';
        return { text: saved[a.track], synced: true, source: 'made by speech to text' };
      case 'radio_top':
      case 'radio_search':
        return stations;
      case 'podcast_top':
      case 'podcast_search':
        return pods;
      case 'podcast_subscriptions':
        return subs;
      case 'podcast_subscribe':
        subs.push(a.item);
        return null;
      case 'podcast_unsubscribe':
        subs.splice(
          subs.findIndex((x) => x.id === a.url),
          1,
        );
        return null;
      case 'get_servers':
        return servers;
      case 'server_albums':
        return serverAlbums;
      case 'server_artists':
        return albums.map((x) => ({
          id: x.artist,
          kind: 'artist',
          title: x.artist,
          subtitle: '1 album',
          art: null,
          source: 'sub-demo',
        }));
      case 'server_playlists':
        return [];
      case 'open_item': {
        if (a.source === 'podcast') {
          const p = pods.find((x) => x.id === a.id) ?? pods[0];
          return {
            item: p,
            description: 'A short demo show about small moments in history.',
            items: [],
            tracks: [1, 2, 3].map((n) =>
              online(
                'podcast',
                n,
                `Episode ${10 - n}: The ${['Clock', 'Map', 'Bell'][n - 1]}`,
                p.title,
                { album: p.title, art: p.art },
              ),
            ),
          };
        }
        const item = serverAlbums.find((x) => x.id === a.id) ?? {
          id: a.id,
          kind: a.kind,
          title: 'Live at Barton Hall',
          subtitle: 'The Demo Dead',
          art: art(30, '77'),
          source: a.source,
        };
        return {
          item,
          description: null,
          items: [],
          tracks: tracks.slice(0, 3).map((t, i) => online(a.source, i, t.title, t.artist)),
        };
      }
      case 'new_releases':
        return serverAlbums.slice(0, 5).map((x, i) => ({
          ...x,
          id: `new-${i}`,
          subtitle: `${x.subtitle} · ${['Album', 'Single', 'EP'][i % 3]}`,
          source: 'catalog',
        }));
      case 'get_looks':
        return [...looks];
      case 'set_look':
        looks.set(a.id, a.look);
        return null;
      case 'translate_lyrics':
        return {
          from: 'en',
          lines: a.lines.map((l: string) => (l.trim() ? `(${a.to}) ${l}` : '')),
          latin: a.lines.map((l: string) => (l.trim() ? 'ya habibi allayl tawil' : '')),
        };
      case 'set_data_saver':
        return false;
      case 'background_options':
        return background;
      case 'set_background_options':
        background = a.options;
        return null;
      case 'phone_car_library':
      case 'player_ready':
      case 'tray_song':
        return null;
      case 'import_tracks':
        imported.push(...a.tracks);
        return null;
      case 'record_track_play':
        return null;
      case 'get_smart_playlists':
        return smart;
      case 'save_smart_playlist': {
        const p = { ...a.playlist, id: a.playlist.id || `s${smart.length + 1}` };
        const i = smart.findIndex((x) => x.id === p.id);
        if (i >= 0) smart[i] = p;
        else smart.push(p);
        return p;
      }
      case 'delete_smart_playlist':
        smart.splice(
          smart.findIndex((x) => x.id === a.id),
          1,
        );
        return null;
      case 'smart_tracks': {
        const rules = a.rules.rules as { field: string; op: string; value: string }[];
        return tracks.filter((t) =>
          rules.every((r) => {
            const v = String(
              (t as unknown as Record<string, unknown>)[r.field] ?? '',
            ).toLowerCase();
            return r.op === 'contains' ? v.includes(r.value.toLowerCase()) : true;
          }),
        );
      }
      case 'get_recap': {
        const top = tracks.slice(0, 8).map((t, i) => [t, 24 - i * 3] as const);
        const counts = (key: 'artist' | 'album') => {
          const m = new Map<
            string,
            { name: string; detail: string; plays: number; art: string | null }
          >();
          for (const [t, n] of top) {
            const c = m.get(t[key]) ?? {
              name: t[key],
              detail: key === 'album' ? t.artist : '',
              plays: 0,
              art: t.art,
            };
            c.plays += n;
            m.set(t[key], c);
          }
          return [...m.values()].sort((x, y) => y.plays - x.plays);
        };
        return {
          plays: 132,
          seconds: 132 * 214,
          tracks: 41,
          artists: 9,
          top_tracks: top,
          top_artists: counts('artist'),
          top_albums: counts('album'),
          top_genres: [
            { name: 'electronic', detail: '', plays: 70, art: null },
            { name: 'jazz', detail: '', plays: 38, art: null },
            { name: 'ambient', detail: '', plays: 24, art: null },
          ],
          by_hour: [1, 0, 0, 0, 0, 0, 1, 3, 6, 8, 7, 5, 6, 7, 6, 5, 6, 8, 11, 14, 13, 10, 6, 3],
          first_play: Math.floor(Date.now() / 1000) - 86400 * 28,
        };
      }
      case 'auto_dj':
        return tracks.filter((t) => !a.ask.queue.some((q: Track) => q.id === t.id)).slice(0, 5);
      case 'remote_status':
        return remoteUrl;
      case 'remote_start':
        remoteUrl = 'http://192.168.1.20:8765/?k=demo-key-1234';
        return remoteUrl;
      case 'remote_stop':
        remoteUrl = null;
        return null;
      case 'remote_update':
        return null;
      case 'get_youtube_key':
        return 'demo-key';
      case 'set_youtube_key':
        return null;
      case 'youtube_popular':
      case 'youtube_search':
        return ytVideos;
      case 'youtube_link':
        return ytVideos[0];
      case 'ytdlp_status':
        return {
          path: '/demo/tools/yt-dlp',
          version: '2026.12.12',
          js_runtime: 'deno',
          ffmpeg: false,
          managed: true,
          can_install: true,
          installing: false,
        };
      case 'ytdlp_install':
      case 'ytdlp_set_path':
        return {
          path: '/demo/tools/yt-dlp',
          version: '2026.12.12',
          js_runtime: 'deno',
          ffmpeg: false,
          managed: true,
          can_install: true,
          installing: false,
        };
      case 'discord_update':
      case 'set_discord_app_id':
      case 'ytdlp_prefetch':
        return null;
      case 'catalog_search': {
        const q = String(a.query);
        const songs = [
          ['Golden Hour Drive', 'Neon Atlas', 'Night Roads', 214, 40],
          ['Paper Satellites', 'Neon Atlas', 'Night Roads', 188, 40],
          ['Golden', 'Mira Vale', 'Glass Houses', 201, 200],
          ['Hold the Light', 'Neon Atlas', 'Static Hearts', 236, 280],
          ['Midnight Arcade', 'The Low Tides', 'Pixel Summer', 175, 120],
          ['Velvet Static', 'Mira Vale', 'Glass Houses', 222, 200],
          ['Northern Lines', 'Neon Atlas', 'Night Roads', 245, 40],
        ].map(([title, artist, album, duration, h], i) => ({
          ...online('catalog', 100 + i, title as string, artist as string, {
            album: album as string,
            duration: duration as number,
            art: art(h as number, (album as string).slice(0, 2).toUpperCase()),
          }),
        }));
        return {
          tracks: songs,
          items: [
            {
              id: '1',
              kind: 'artist',
              title: 'Neon Atlas',
              subtitle: 'Artist · 1.2M fans',
              art: art(40, 'NA'),
              source: 'catalog',
            },
            {
              id: '2',
              kind: 'artist',
              title: 'Mira Vale',
              subtitle: 'Artist · 640K fans',
              art: art(200, 'MV'),
              source: 'catalog',
            },
            {
              id: '3',
              kind: 'album',
              title: 'Night Roads',
              subtitle: 'Neon Atlas · 2024',
              art: art(40, 'NI'),
              source: 'catalog',
            },
            {
              id: '4',
              kind: 'album',
              title: 'Glass Houses',
              subtitle: 'Mira Vale · 2023',
              art: art(200, 'GL'),
              source: 'catalog',
            },
            {
              id: '5',
              kind: 'album',
              title: 'Static Hearts',
              subtitle: 'Neon Atlas · 2021',
              art: art(280, 'ST'),
              source: 'catalog',
            },
          ].filter((i) => i.kind !== 'artist' || q.length > 2),
        };
      }
      case 'import_spotify_link':
        throw 'Spotify import needs the desktop app';
      case 'spotify_links':
        return [
          {
            playlist: playlists[0]?.id,
            spotify: 'demo',
            name: playlists[0]?.name,
            checked: Math.floor(Date.now() / 1000) - 300,
            error: null,
            partial: true,
          },
        ];
      case 'spotify_auto':
        return { on: spotifyAuto, error: null };
      case 'set_spotify_auto':
        spotifyAuto = a.on;
        return null;
      case 'spotify_sync':
        return 0;
      case 'spotify_unlink':
        return null;
      case 'phone_volume':
        return null;
      case 'sync_play_on':
        remote = { ...remote, ...a.now, start: 0, duration: 0 };
        remoteAt = Date.now();
        return null;
      case 'sync_take': {
        const now = peerNow();
        remote.playing = false;
        return now;
      }
      case 'sync_control': {
        const { c, v } = a.control;
        remote = peerNow();
        remoteAt = Date.now();
        const go = (i: number) => {
          remote.index = Math.max(0, Math.min(remote.queue.length - 1, i));
          remote.position = 0;
        };
        if (c === 'toggle') remote.playing = !remote.playing;
        else if (c === 'play' || c === 'pause') remote.playing = c === 'play';
        else if (c === 'next') go(remote.index + 1);
        else if (c === 'prev') go(remote.index - 1);
        else if (c === 'jump') go(v);
        else if (c === 'seek') remote.position = v;
        else if (c === 'volume') ((remote.volume = v), (remote.muted = false));
        else if (c === 'mute') remote.muted = !remote.muted;
        else if (c === 'shuffle') remote.shuffle = !remote.shuffle;
        return null;
      }
      case 'cache_info':
        return { enabled: true, limit_mb: 2048, used_bytes: 412_000_000, songs: 97 };
      case 'set_cache':
      case 'clear_cache':
        return null;
      case 'downloads':
        return { tracks: downloaded, bytes: downloaded.length * 4_200_000 };
      case 'download_song':
        return new Promise((done) =>
          setTimeout(() => {
            downloaded.unshift(a.track);
            done(null);
          }, 700),
        );
      case 'remove_downloads':
        for (const u of a.uris)
          downloaded.splice(
            downloaded.findIndex((t) => t.uri === u),
            1,
          );
        return null;
      case 'stop_download':
        return null;
      case 'get_discord_app_id':
        return '';
      case 'update_check':
        return {
          current: '0.3.0',
          latest: '0.3.1',
          available: true,
          notes: '',
          url: 'https://github.com/soloa715/melody/releases/latest',
          can_install: true,
          size: 0,
        };
      case 'update_install':
        return 'https://github.com/soloa715/melody/releases/latest';
      case 'ytdlp_update':
        return 'yt-dlp is up to date (2026.12.12)';
      case 'ytdlp_search':
        return a.site === 'soundcloud' ? scTracks : ytVideos;
      case 'ytdlp_open':
        return [...ytVideos, ...scTracks];
      case 'ytdlp_radio':
        return ytVideos;
      case 'song_failed':
        return {
          playable: false,
          why: 'Demo songs from the internet have no sound',
          everything: false,
        };
      case 'ytdlp_check':
        return null;
      case 'ytdlp_download':
        return { ...a.track, source: 'local', uri: `/Music/Melody/${a.track.title}.m4a` };
      case 'get_download_dir':
        return '/home/kareem/Music/Melody';
      case 'set_download_dir':
        return null;
      case 'spotify_status':
        return {
          client_id: 'demo',
          user: 'Kareem',
          redirect: 'http://127.0.0.1:8766/callback',
        };
      case 'spotify_playlists':
        return albums.map((_, i) => ({
          id: `sp${i}`,
          kind: 'playlist',
          title: ['Morning Run', 'Focus', 'Road Trip'][i % 3],
          subtitle: `Kareem · ${12 + i * 7} songs`,
          art: tracks[i * 3].art,
          source: 'spotify',
        }));
      case 'spotify_playlist_tracks':
      case 'spotify_liked':
      case 'spotify_search':
        return spTracks;
      case 'spotify_devices':
        return [
          { id: 'pc', name: 'DESKTOP-PC', kind: 'Computer', active: true, volume: 70 },
          { id: 'ph', name: 'Pixel 8', kind: 'Smartphone', active: false, volume: 50 },
        ];
      case 'spotify_state':
        return {
          playing: true,
          position: 14,
          track: spTracks[1],
          device: { id: 'pc', name: 'DESKTOP-PC', kind: 'Computer', active: true, volume: 70 },
          shuffle: false,
          repeat: 'off',
        };
      case 'spotify_play':
      case 'spotify_cmd':
      case 'spotify_logout':
        return null;
      case 'find_duplicates':
        return [[tracks[0], { ...tracks[0], id: 'dup', uri: 'demo-copy.flac' }]];
      case 'remove_from_library':
      case 'now_playing':
        return null;
      case 'edit_tags':
        return tracks.filter((t) => a.ids.includes(t.id)).map((t) => ({ ...t, ...a.edit }));
      case 'listenbrainz_user':
        return lbUser;
      case 'set_listenbrainz_token':
        lbUser = a.token ? 'demo-listener' : '';
        return lbUser;
      case 'somafm_channels':
        return stations.slice(0, 3).map((s, i) => ({
          ...s,
          id: `soma${i}`,
          title: `SomaFM ${['Groove Salad', 'Drone Zone', 'Lush'][i]}`,
        }));
      case 'open_link':
        return [online('url', 0, 'Pasted link', 'example.com')];
      case 'import_playlist_text':
      case 'import_playlist_file': {
        const p = {
          id: `p${playlists.length + 1}`,
          name: a.name || 'Imported playlist',
          ids: tracks.slice(0, 2).map((t) => t.id),
        };
        playlists.push(p);
        return {
          playlist: { id: p.id, name: p.name, created_at: 0, updated_at: 0, track_count: 2 },
          matched: 2,
          missing: ['Unknown Band – Rare B-side'],
        };
      }
      case 'get_folders':
        return ['~/Music (demo)'];
      case 'scan_library':
        return { scanned: 6, total: 6, added: 0, removed: 0, errors: 0, done: true };
      default:
        return null;
    }
  });
}
