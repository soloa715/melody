<p align="center"><img src="src-tauri/icons/icon.svg" width="120" alt=""></p>

# Melody

A modern music client with custom letter-by-letter lyric rendering, built with **Rust (Tauri 2)** + **Svelte 5**.

```
      ♫  M E L O D Y  ♫
    ┏━━━━━━━━━━━━━━━━━━━┓
    ┃  ███╗   ███╗ ██████╗ ┃
    ┃  ████╗ ████║██╔═══██╗┃
    ┃  ██╔████╔██║██║   ██║┃
    ┃  ██║╚██╔╝██║██║   ██║┃
    ┃  ██║ ╚═╝ ██║╚██████╔╝┃
    ┃  ╚═╝     ╚═╝ ╚═════╝ ┃
    ┗━━━━━━━━━━━━━━━━━━━┛
```

## ✨ Features

- 🎵 **Plays your music library**: MP3, FLAC, OGG/Opus, AAC/M4A, WAV and more. Add folders and Melody scans them, reads the tags and cover art, and picks up changes each time it starts.
- 📝 **Letter-by-letter lyrics**: synced lyrics light up letter by letter, with per-word colours and animations (glow, bounce, shake, scale, rotate, gradient, slide, wave, pulse, flip). Click a line to jump to it.
- 🌟 **Key words stand out**: hundreds of words in English, Spanish, French and Arabic have their own colour and an effect that acts them out: fire flickers, rain falls, a heart beats, ice freezes. Words from the title and long-held notes stand out too. Settings → Lyrics turns this down or off.
- 🌍 **Translation under the lyrics** (the translate button in Now Playing, or Settings → Lyrics): each line in one of 12 languages, and Arabic, Japanese and other scripts also in Latin letters. Uses Google Translate, and is off until you turn it on.
- 🎤 **Karaoke**: the microphone button turns the singer down. It works on stereo songs with the voice in the middle; some songs keep more of it than others.
- 🔎 **Lyrics found automatically**: from `.lrc` files next to your songs, lyrics embedded in tags, or online from [LRCLIB](https://lrclib.net) (free, no account). Edit or paste lyrics right in the app.
- 🎤 **Lyrics written by listening**: for songs nobody has lyrics for, a speech model on your computer listens and writes them, timed word by word, on your graphics card (Vulkan, or Metal on Macs with Apple's chips) or on the processor. Settings → Lyrics downloads a [Whisper](https://github.com/ggml-org/whisper.cpp) model (60 to 574 MB), or uses a model in your own [Ollama](https://docs.ollama.com/capabilities/audio) that can hear audio (timed line by line; phones can use the Ollama on your computer). Start it from a song without lyrics or from "Choose other lyrics", or let it run by itself. It also **fixes lyrics timing**: lyrics that are out of step, or just a sheet of text, keep their words and get their times from the singing (the clock button in Now Playing, "Fix lyrics timing" on phones), with undo. Building Melody needs CMake, libclang and, on Windows and Linux, the [Vulkan SDK](https://vulkan.lunarg.com/) (on Ubuntu 24.04: `glslc libvulkan-dev`) for this.
- 🎚️ **Proper player**: queue you can reorder, play next, shuffle, repeat one/all, seeking, volume, and it resumes where you left off.
- 🗂️ **Library**: home page that starts with what you played last, then mixes and new releases by your favourite artists, songs, albums, artists, favourites, playlists, search, right-click menus everywhere.
- ⌨️ **Controls everywhere**: keyboard shortcuts, hardware media keys, and the OS media controls (lock screen, notification area).
- 🌙 Dark, light or system theme with a custom accent colour, and a phone-friendly layout.

- 📌 **Playlists your way**: pin them to the top, sort them into folders and give them your own cover (right-click, or hold on phones). Paired devices get the same. Adding a song twice asks first.
- 🪟 **Keeps playing in the tray** when you close the window while music plays (Settings → Appearance), and can start with your computer.
- ⏭️ **Songs that fail are skipped** after a second try, so the music doesn't stop.

### On Android

- ⌚ **Watch app** for Wear OS that works without the phone: search, play and download on the watch, with your playlists, mixes and favorites from the phone. It can also control what plays on the phone ([how to install it](#-watch-wear-os)).
- 🧩 **Home screen widget** with the cover and buttons, and **Android Auto**: mixes, playlists, favourites and recent songs in the car. Melody has to be open on the phone, because the music plays there. Android Auto only shows apps from outside the Play Store after you turn on **Unknown sources** in its developer settings (tap its version number ten times to get them).
- 📶 **Mobile data**: smaller songs away from Wi-Fi, and downloads that wait for it (Settings → Mobile data).
- 📱 Bottom tabs, a small player you swipe to change songs, and a full-screen player: drag down to close, swipe the cover to skip, double-tap its sides to jump 10 seconds.
- 👉 Swipe a song right to queue it, left to like it; hold it for everything else. Drag songs by their handle in the queue.
- ✨ Animations throughout (Settings → Appearance turns them off; the system's "remove animations" is respected). The screen stays on while lyrics are open.
- To work on these screens in a browser: `npm run dev`, then open `/?phone`.

### Google Drive sync

Users just press **Sign in with Google**. The app's own Google client is built in from two environment variables, which CI reads from repository secrets of the same names:

| Secret                        | Value                                                                                                                   |
| ----------------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| `MELODY_GOOGLE_CLIENT_ID`     | Client ID of an OAuth client of type **Desktop app** (also right for Android, because the sign-in returns to 127.0.0.1) |
| `MELODY_GOOGLE_CLIENT_SECRET` | Its client secret                                                                                                       |

The Google Cloud project needs the Google Drive API turned on, and the app published ("In production"); in testing mode, sign-ins expire after seven days. The only scope is `drive.appdata`, which Google lists as non-sensitive. Builds without the secrets work, with Drive sync hidden. A desktop client's secret can be read out of the app, so don't use the client for anything else.

### Sound

- 🎚️ **10-band equalizer** with 14 presets (Rock, Vocal, Bass boost, Late night…) and a preamp.
- 🔀 **Crossfade** up to 12 seconds, or **gapless** playback with no silence between songs.
- 📏 **The same volume for every song**, by track or album: from ReplayGain tags, from Navidrome/Jellyfin, or measured by Melody while a song plays for the first time.
- ⏩ **Speed** from 0.5× to 2× (pitch kept), and an **A-B loop** for practising.
- 🌙 **Sleep timer**: after a number of minutes or at the end of the song, with a gentle fade-out.
- 📊 **Visualizer** on the Now Playing screen: bars, waveform or ring.

### Library tools

- 👥 **One entry per artist and album**: the same artist or album from your files, YouTube, servers and the catalogue is merged ("Daft Punk", "Daft Punk - Topic", "DaftPunkVEVO" and "Daft Punk feat. …" are one artist; deluxe and remastered editions are one album).

- ✨ **Smart playlists** from rules (genre, artist, year, plays, added or played in the last N days, favourites…), with any/all matching, order and limit. They update by themselves.
- 🏷️ **Tag editor**: right-click songs → Edit info… to fix title, artist, album, year, genre and track numbers in the files, for one song or many at once.
- 👯 **Duplicate finder** (Settings → Library tools).
- 👀 **Folder watching**: songs copied into or deleted from your music folders show up without a rescan.
- 📈 **ListenBrainz scrobbling** with "playing now", using the token from your ListenBrainz settings.

### Listening extras

- 💫 **Same vibe**: a song you pick on its own, from search or Home, is followed by songs that feel like it, not by the next search result. Melody combines what people play next to that song on YouTube with Deezer's artist radio and similar artists, compares tempo, loudness and age, keeps artists varied, and leaves out other versions and artists you skip. Playlists and albums keep their order. The switch is in the Sound panel.
- 🎧 **Auto DJ** (Sound panel): the same when a playlist or album ends. Offline, the songs come from your library, by artist, genre and era.
- 📊 **Recap**: hours listened, top songs, artists, albums and genres, and when in the day you listen, for the last 7 or 30 days, this year or all time.
- 🪟 **Mini player** (P, or the button next to the volume): a small always-on-top window with cover, controls and seek bar.
- 🔁 **One player on all your devices**: while a paired phone or computer on your Wi-Fi plays, its song shows in the player of the others, with play, skip, seek, volume, shuffle, repeat, the queue and lyrics all working from there. Songs you pick play on that device; **Play here** brings the music over. Pair devices in Settings → Your devices; both need version 0.7.0 or newer.
- 📱 **Phone remote** (Settings → Phone remote): open a link on any phone on the same Wi-Fi to play, pause, skip, seek and change volume. The link carries a random key; nothing to install.
- 🎨 **Album-art colours** (Settings → Appearance): the accent colour follows the cover of the song that's playing.

### Online sources

- 🔎 **One search, like a streaming app**: type a song, artist or album in the sidebar and get clean results (top result, songs, artists, albums) from Deezer's free public catalogue, plus matches in your own library. Press play and Melody finds the best recording of that exact song (YouTube Music first, then YouTube, checking title, artist, version and length), remembers the match and plays it.
- ⬇️ **Downloads**: the download button on a YouTube song, playlist or album keeps it on this device to play without internet. A downloaded playlist also downloads the songs added to it later. They're on the Downloads page and stay until you remove them; Settings → Downloads & storage shows the space they use.
- 🔗 **Links in search**: paste a YouTube, YouTube Music or other link in the search box to see its songs, play them, download them (from YouTube) or save them as a playlist. Playlists and albums have their own find and sort, deleting has Undo, and the queue can be saved as a playlist.
- 💾 **Song cache**: songs you play, and the next ones in your queue, are saved on disk so they start instantly and replay offline. Settings → Downloads & storage sets the size (2 GB by default) or turns it off; the songs played longest ago make room for new ones.
- 🟢 **Spotify playlist sync**: paste a public Spotify playlist or album link (Import & links, or the Spotify page). No Spotify account needed; each song becomes a catalogue song that plays from its best match. The playlist then follows Spotify: songs added, removed or moved there change in Melody too, checked at start and every 20 minutes, or right away with **Sync with Spotify**. Songs you add to or remove from the Melody copy stay that way, and nothing is changed on Spotify. Without a Spotify sign-in only the first 100 songs of a playlist can be read.

- 🏠 **Your own server**: Navidrome / Subsonic-compatible servers (Airsonic, Gonic, Funkwhale, Ampache, Koel…), Jellyfin / Emby and Plex. Browse albums, artists and playlists, search, random mixes, server favourites. Plays are reported back to the server. Melody keeps only the login token, never your password.
- 📁 **Shared folders (WebDAV)**: Nextcloud, ownCloud, Synology/QNAP/TrueNAS or any WebDAV share. Browse folders and play files with their cover art. (WebDAV has no tokens, so use an app password; it is kept on your computer.)

- ▶️ **YouTube, YouTube Music and more (yt-dlp)**: songs from the search play through YouTube or YouTube Music, and you can paste a link from any site [yt-dlp](https://github.com/yt-dlp/yt-dlp) supports (Bandcamp, Mixcloud, Vimeo, playlists, albums, channels). Songs play as audio in Melody's own player, so the equalizer, crossfade, ReplayGain, visualizer and queue all apply. Right-click a YouTube song for **Start song radio** (YouTube's mix of similar songs) or **Save as a file** (downloads the audio into your music folder, tagged, with cover art). Songs start through [YouTube.js](https://github.com/LuanRT/YouTube.js) first, which finds a song's audio in well under a second; yt-dlp takes over when it can't. Settings → Updates & playback installs yt-dlp and Deno (which YouTube needs) from their GitHub releases, verified against their SHA-256 sums, or uses a yt-dlp you installed. Playlist import also falls back to YouTube Music for songs it can't find elsewhere. Note: this goes against YouTube's terms of service; it's meant for personal listening. Without yt-dlp, YouTube falls back to the official embedded player.
- 🟢 **Spotify**: browse your playlists and liked songs, search, and play them on any Spotify app (this computer, phone or speaker) with Melody as the remote. Once signed in, all your Spotify playlists and liked songs come into Melody by themselves and follow Spotify: new, changed, renamed and deleted playlists are picked up within about 5 minutes. Playlists you delete in Melody stay away, one with songs you added yourself is kept when its original goes, and a switch on the Spotify page turns this off. Needs a free client id made by someone with Spotify Premium from the Spotify developer dashboard, with redirect URI `http://127.0.0.1:8766/callback`.

- 🔗 **Links**: paste any stream, audio file or M3U/PLS playlist address and play it.
- 📥 **Playlist import**: bring playlists from Spotify (Exportify CSV), Apple Music/iTunes (text or XML export), YouTube Music/Deezer/Tidal (TuneMyMusic or Soundiiz CSV), M3U/PLS/XSPF, or a pasted "Artist - Title" list. Melody matches each song to your library and connected servers and lists what it couldn't find. Export any playlist as M3U.

Online songs work like local ones: queue them, favourite them, add them to playlists.

### Coming next

More sources (cloud drives, MusicBrainz artwork, previews), Last.fm, Discord status, casting and signed release builds. See the plan in the project.

## Download and updates

Every release is on the [releases page](https://github.com/soloa715/melody/releases/latest):
`Melody_<version>_x64-setup.exe` for Windows, `.AppImage` or `.deb` for Linux, and `.dmg` for macOS 10.15 or newer.
The installer already contains yt-dlp and Deno, so YouTube and the other yt-dlp sites work right away, and yt-dlp keeps itself up to date.

### 📱 Android

`Melody_<version>_android.apk` is the Android app (64-bit phones, Android 7 or newer). Open it on the phone and allow installing from your browser when Android asks. yt-dlp can't run on Android, so the phone app finds and plays YouTube and YouTube Music songs with [NewPipeExtractor](https://github.com/TeamNewPipe/NewPipeExtractor), built into the app. Music keeps playing with the screen off, with controls in the notification, on the lock screen and on headsets. On first start Melody asks to read the phone's music and adds its Music and Download folders. When a new version is out, the update banner downloads the new APK for Android to install. Desktop-only parts (Discord status, the mini player, keyboard shortcuts, saving YouTube songs to files) are left out.

#### ⌚ Watch (Wear OS)

`Melody_<version>_watch.apk` is the app for Wear OS watches (Wear OS 2 or newer; not for Apple, Fitbit or older Samsung watches with Tizen). It searches YouTube Music, plays through Bluetooth headphones or the watch's speaker, and downloads songs and playlists to play without internet, over the watch's own Wi-Fi or mobile data or through the phone. Playlists you download get their new songs too. Hold a song for more choices.

The phone app sends its playlists, mixes and favorites to the watch while it is open, and hearts tapped on the watch come back to it. Songs from your phone's own files or a music server only play on the phone. **Playing on this watch** at the bottom of the watch's home screen switches to the phone, where the watch then is a remote with karaoke and volume (also with the crown or bezel).

Use the watch and the phone app from the same release, because Android only lets them talk when both have the same signature.

Watches can't open an APK by themselves, so install it from a computer on the same Wi-Fi with [adb](https://developer.android.com/tools/releases/platform-tools):

1. On the watch, open Settings > System > About and tap the build number seven times. Then turn on Settings > Developer options > Wireless debugging.
2. Tap **Pair new device** there and run `adb pair <address:port on the watch>` with the code it shows.
3. Go back one screen and run `adb connect <address:port shown there>`, then `adb install Melody_<version>_watch.apk`.

Build both apps yourself with the Android SDK and NDK: `bash scripts/android-build.sh`.

Melody updates itself: it checks the latest GitHub release when it starts and every 12 hours, shows a banner when there's a new version, and **Install and restart** downloads it, checks it against the release's `SHA256SUMS`, installs it and starts the new version (Windows and AppImage; on macOS and .deb it opens the release page). Settings → Updates has **Check now**.

**Making a release**: bump `version` in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `package.json`, and merge to `main`. [`.github/workflows/release.yml`](.github/workflows/release.yml) builds every platform and publishes release `v<version>` with checksums and notes from the merged pull requests.

## 🚀 Quick start

Prerequisites: [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 20+, and the [Tauri system dependencies](https://v2.tauri.app/start/prerequisites/) for your OS.

On Linux, audio playback in the webview needs GStreamer plugins:

```bash
sudo apt install gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav
```

```bash
npm install
npm run tauri:dev      # run the app
npm run tauri:build    # build installers
```

`npm run dev` alone opens the UI in a normal browser with demo songs and lyrics, which is handy for working on the interface.

### Checks

```bash
npm run check   # Svelte/TypeScript
npm test        # lyric parser tests
cd src-tauri && cargo test && cargo clippy --all-targets -- -D warnings
```

## 🏗️ How it fits together

```
src/                     Svelte 5 frontend
  lib/player.svelte.ts   audio player: <audio> + Web Audio graph (EQ, analyser), queue, shuffle, repeat
  lib/lyrics.ts          lyric parser (LRC, word-timed LRC, Melody styles)
  lib/components/        LyricView (letter-by-letter renderer), PlayerBar, NowPlaying, Queue, …
  lib/views/             pages: Home, Songs, Albums, Artists, Playlists, Search, Settings
  lib/demo.ts            fake data for running in a browser
src-tauri/src/           Rust backend
  db.rs                  SQLite library, playlists, play history
  scanner.rs             folder scanning, tags and cover art (lofty)
  server.rs              local media server: streams files and remote audio to the player
  lyrics.rs              finds lyrics (saved, .lrc, embedded, LRCLIB)
  sources/               online sources: radio, podcasts, subsonic, jellyfin, audius, archive
  commands.rs            commands the frontend calls
```

Playback runs in the webview so the equalizer, crossfade and visualizer can use Web Audio. Audio reaches it through a small HTTP server on `127.0.0.1` (random port, random access token), which serves local files with seeking support and will relay streams from online sources.

## 🎵 Lyric format

Standard `.lrc` files work as they are. For word timing, colours and animations, Melody reads this extended format:

```lrc
[00:12.50]<00:12.50,00:13.20>[c:#00d9ff][a:glow]Midnight<00:13.30,00:13.70>drive<00:14.20,00:14.60>[c:#ff00aa][a:bounce]neon
```

- `[mm:ss.xx]` starts the line
- `<start,end>` times a word (`<start>` alone also works, as in "A2" word-timed LRC)
- `[c:#hex]` colours the word, `[a:name]` animates it

## 🔒 Privacy

Melody keeps your data on your own devices. See the [privacy policy](PRIVACY.md).

## 📄 License

[GPL-3.0-or-later](LICENSE). Melody uses [NewPipeExtractor](https://github.com/TeamNewPipe/NewPipeExtractor) (GPL-3.0) in its Android app, so Melody as a whole is GPL-3.0 too.
