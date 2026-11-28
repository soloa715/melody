# ♫ Melody ♫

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

- 🎵 **High-quality audio playback** — Rodio + Symphonia (MP3, FLAC, OGG, WAV, M4A, AAC, OPUS)
- 📝 **Custom lyric renderer** — Letter-by-letter typewriter effect with per-word colors & animations
- 🎨 **Animations**: Glow, Bounce, Shake, Scale, Rotate, Gradient, Slide, Wave, Pulse, Flip
- 📱 **Cross-platform** — Windows, macOS, Linux, Android (iOS planned)
- 🗃️ **Music library** — Auto-scan, metadata extraction (ID3, MP4, Vorbis), playlists
- 🔍 **Smart search** — By title, artist, album, genre
- 🌙 **Dark/Light/System themes** with customizable accent colors
- ⌨️ **Global media keys** — Play/pause, next, previous, stop
- 📱 **Mobile optimized** — Touch-friendly, responsive layouts

## 🚀 Quick Start

### Prerequisites

- **Rust** (latest stable) — `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
- **Node.js** 18+ — `https://nodejs.org/`
- **Tauri CLI** — `cargo install tauri-cli@2`
- **Windows**: Visual Studio Build Tools (C++ workload)
- **Android**: Android Studio + SDK + NDK (for mobile builds)

### Desktop Development

```bash
# Clone and enter
git clone <your-repo>
cd melody

# Install frontend deps
npm install

# Run in development mode
npm run tauri:dev
```

### Android Development

```bash
# Initialize Android project (first time only)
npm run tauri:android:init

# Build APK
npm run tauri:build:android

# The APK will be at:
# src-tauri/gen/android/app/build/outputs/apk/debug/app-debug.apk
```

## 📁 Project Structure

```
melody/
├── src/                    # Svelte 5 frontend
│   ├── lib/
│   │   ├── components/     # UI components
│   │   │   ├── LyricRenderer.svelte   # Core lyric display
│   │   │   ├── PlayerControls.svelte  # Media controls
│   │   │   ├── LibraryView.svelte     # Library browser
│   │   │   ├── NowPlaying.svelte      # Full-screen player
│   │   │   └── AlbumArt.svelte        # Album art component
│   │   ├── stores/         # Svelte stores (state management)
│   │   │   ├── player.ts    # Playback state
│   │   │   ├── lyrics.ts    # Lyric sync & rendering
│   │   │   ├── library.ts   # Music library
│   │   │   └── settings.ts  # App settings
│   │   ├── utils/          # Utilities
│   │   │   ├── tauri.ts     # Type-safe Tauri commands
│   │   │   ├── animations.ts # Animation presets
│   │   │   └── format.ts    # Time/file formatting
│   │   └── types.ts         # TypeScript types
│   ├── App.svelte          # Main app component
│   ├── main.ts             # Entry point
│   └── app.css             # Global styles
├── src-tauri/              # Rust backend
│   ├── src/
│   │   ├── main.rs         # Entry point
│   │   ├── audio.rs        # Audio engine (rodio + symphonia)
│   │   ├── lyrics.rs       # Lyric parser (LRC, enhanced LRC, JSON)
│   │   ├── library.rs      # Library scanner (SQLite)
│   │   ├── metadata.rs     # Tag reader (lofty)
│   │   └── commands.rs     # Tauri commands
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   └── build.rs
├── package.json
├── vite.config.ts
├── tsconfig.json
└── index.html
```

## 🎵 Lyric Format

Melody supports **Enhanced LRC** with per-word timing, colors, and animations:

```lrc
[ti:Song Title]
[ar:Artist]
[al:Album]
[duration:240.5]
[offset:0]

[0:12.50]<12.50,13.20>[c:#00d9ff][a:glow]Midnight<13.30,13.70> drive<13.80,14.10> through<14.20,14.60>[c:#ff00aa][a:bounce] neon<14.70,15.10>[a:scale] lights
```

Or **JSON** for full control:

```json
{
  "title": "Midnight Drive",
  "artist": "Artist",
  "duration": 240.5,
  "offset": 0,
  "lines": [
    {
      "words": [
        {"text": "Midnight", "start": 12.5, "end": 13.2, "color": "#00d9ff", "anim": "glow"},
        {"text": "drive", "start": 13.3, "end": 13.7},
        {"text": "neon", "start": 14.2, "end": 14.6, "color": "#ff00aa", "anim": "bounce"}
      ],
      "start": 12.5,
      "end": 15.1
    }
  ]
}
```

### Animation Types

| Animation | Class | Description |
|-----------|-------|-------------|
| `glow` | `anim-glow` | Pulsing text shadow |
| `bounce` | `anim-bounce` | Bouncy scale/translate |
| `shake` | `anim-shake` | Horizontal shake |
| `scale` | `anim-scale` | Pop-in scale |
| `rotate` | `anim-rotate` | 3D rotation entrance |
| `gradient` | `anim-gradient` | Animated gradient text |
| `slide` | `anim-slide` | Slide up from bottom |
| `wave` | `anim-wave` | Sequential wave motion |
| `pulse` | `anim-pulse` | Subtle scale pulse |
| `flip` | `anim-flip` | 3D flip |

## ⌨️ Keyboard Shortcuts

| Key | Action |
|-----|--------|
| `Space` | Play/Pause |
| `←` / `→` | Seek -5s / +5s |
| `↑` / `↓` | Volume up/down |
| `M` | Mute |
| `S` | Toggle shuffle |
| `R` | Cycle repeat mode |
| `F` | Toggle fullscreen lyrics |
| `Esc` | Close fullscreen / dialogs |

## 🔧 Configuration

Settings are stored in `settings.json` (via Tauri store plugin):

```json
{
  "theme": "system",
  "equalizer": [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  "crossfade": 0,
  "normalize_volume": false,
  "gapless_playback": true,
  "show_lyrics": true,
  "lyrics_font_size": 1.0,
  "lyrics_animation_speed": 1.0,
  "background_blur": 0.5,
  "auto_fetch_lyrics": true,
  "lyrics_provider": "lrclib"
}
```

## 📦 Building

### Desktop

```bash
# Development build
npm run tauri:dev

# Production build
npm run tauri:build
```

Output:
- Windows: `src-tauri/target/release/bundle/msi/` or `nsis/`
- macOS: `src-tauri/target/release/bundle/dmg/` or `app/`
- Linux: `src-tauri/target/release/bundle/deb/` or `appimage/`

### Android APK

```bash
# Requires Android SDK/NDK configured
npm run tauri:build:android
```

Output: `src-tauri/gen/android/app/build/outputs/apk/release/app-release.apk`

### Icons

Place icons in `src-tauri/icons/`:
- `32x32.png`, `128x128.png`, `128x128@2x.png`
- `icon.icns` (macOS)
- `icon.ico` (Windows)

## 🛠️ Development

```bash
# Frontend only (with HMR)
npm run dev

# Type check
npm run check

# Lint
npm run lint

# Format
npm run format
```

## 📄 License

MIT OR Apache-2.0

## 🙏 Acknowledgments

- [Tauri](https://tauri.app/) — Rust + WebView framework
- [Svelte](https://svelte.dev/) — Reactive UI framework
- [Rodio](https://github.com/RustAudio/rodio) — Audio playback
- [Symphonia](https://github.com/pdeljanov/Symphonia) — Audio decoding
- [Lofty](https://github.com/open-rs/lofty) — Metadata reading