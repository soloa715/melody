# Bundled tools

`scripts/fetch-tools.mjs` downloads yt-dlp and Deno here before `tauri build`
(it runs as part of `beforeBuildCommand`), and the installer ships them, so
YouTube and the other yt-dlp sites work right after installing Melody.

The binaries are not committed. At runtime Melody keeps its own, newer copy of
yt-dlp in its data folder and updates it daily.
