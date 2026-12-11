import { defineConfig } from 'vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import { readFileSync } from 'node:fs';
import type { Plugin } from 'vite';

// In the browser demo, serve the embedded-player page the Rust media server serves in the app.
const embedPage = (): Plugin => ({
  name: 'melody-embed-page',
  configureServer(server) {
    server.middlewares.use('/embed', (_req, res) => {
      res.setHeader('Content-Type', 'text/html; charset=utf-8');
      res.setHeader('Referrer-Policy', 'strict-origin-when-cross-origin');
      res.end(readFileSync('src-tauri/src/embed.html'));
    });
  },
});

const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [svelte(), embedPage()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: 'ws', host, port: 1421 } : undefined,
    watch: { ignored: ['**/src-tauri/**'] },
  },
  build: {
    target: 'es2021',
    sourcemap: false,
  },
});
