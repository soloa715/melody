// Downloads yt-dlp and Deno for the target being built into src-tauri/tools, so the
// installer ships them and YouTube works right after installing Melody.
// Every file is checked against the SHA-256 sums its project publishes.
//
// Runs from `beforeBuildCommand`; Tauri sets TAURI_ENV_TARGET_TRIPLE there.
// Set MELODY_SKIP_TOOLS=1 to skip (the app then downloads them on first start).

import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import {
  chmodSync,
  existsSync,
  mkdirSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const out = join(dirname(fileURLToPath(import.meta.url)), '..', 'src-tauri', 'tools');
const YT = 'https://github.com/yt-dlp/yt-dlp/releases/latest/download';
const DENO = 'https://github.com/denoland/deno/releases/latest/download';

function hostTriple() {
  const arch = process.arch === 'arm64' ? 'aarch64' : 'x86_64';
  if (process.platform === 'win32') return `${arch}-pc-windows-msvc`;
  if (process.platform === 'darwin') return `${arch}-apple-darwin`;
  return `${arch}-unknown-linux-gnu`;
}

// What to fetch for a target: yt-dlp's unpacked build (a zip; it starts much faster
// than the single-file one) and Deno builds (with the name each gets).
function plan(triple) {
  const win = triple.includes('windows');
  const arm = triple.startsWith('aarch64');
  if (win)
    return {
      ytdlp: arm ? 'yt-dlp_win_arm64.zip' : 'yt-dlp_win.zip',
      deno: [[`${arm ? 'aarch64' : 'x86_64'}-pc-windows-msvc`, 'deno.exe']],
    };
  if (triple.includes('apple-darwin')) {
    const both = triple.startsWith('universal');
    const arches = both ? ['aarch64', 'x86_64'] : [arm ? 'aarch64' : 'x86_64'];
    return {
      ytdlp: 'yt-dlp_macos.zip',
      deno: arches.map((a) => [`${a}-apple-darwin`, both ? `deno-${a}` : 'deno']),
    };
  }
  if (triple.includes('linux') && !triple.includes('android'))
    return {
      ytdlp: arm ? 'yt-dlp_linux_aarch64.zip' : 'yt-dlp_linux.zip',
      // Kept zipped: the AppImage bundler checks every program it finds for missing
      // libraries, and yt-dlp's own Python libraries trip it. Melody unpacks it once.
      zipped: true,
      deno: [[`${arm ? 'aarch64' : 'x86_64'}-unknown-linux-gnu`, 'deno']],
    };
  return null;
}

async function get(url) {
  const r = await fetch(url, { redirect: 'follow' });
  if (!r.ok) throw new Error(`${url}: HTTP ${r.status}`);
  return Buffer.from(await r.arrayBuffer());
}

function checksum(sums, name) {
  const hex = /^[0-9a-f]{64}$/i;
  for (const line of sums.split('\n')) {
    const [h, n] = line.trim().split(/\s+/);
    if (h && hex.test(h) && n?.replace(/^\*/, '') === name) return h.toLowerCase();
  }
  const all = sums.split(/\s+/).filter((w) => hex.test(w));
  return all.length === 1 ? all[0].toLowerCase() : null;
}

async function verified(url, sumsUrl, name) {
  const want = checksum((await get(sumsUrl)).toString('utf8'), name);
  if (!want) throw new Error(`no checksum published for ${name}`);
  const data = await get(url);
  const got = createHash('sha256').update(data).digest('hex');
  if (got !== want) throw new Error(`${name}: checksum mismatch`);
  return data;
}

function save(name, data) {
  const p = join(out, name);
  writeFileSync(p, data);
  chmodSync(p, 0o755);
  console.log(`  ${name} (${(data.length / 1e6).toFixed(1)} MB)`);
}

function unzip(zip, dir) {
  mkdirSync(dir, { recursive: true });
  const file = join(dir, '..', `.melody-${process.pid}.zip`);
  writeFileSync(file, zip);
  // bsdtar (Windows, macOS) reads zip files; Linux runners have unzip.
  if (process.platform === 'linux') execFileSync('unzip', ['-q', '-o', file, '-d', dir]);
  else execFileSync('tar', ['-xf', file, '-C', dir]);
  rmSync(file, { force: true });
}

function unzipDeno(zip, inner) {
  const dir = join(tmpdir(), `melody-deno-${process.pid}-${Date.now()}`);
  unzip(zip, dir);
  const data = readFileSync(join(dir, inner));
  rmSync(dir, { recursive: true, force: true });
  return data;
}

/** YouTube.js and Melody's script for it in one file, which Deno runs. */
async function bundleYoutube() {
  const { build } = await import('esbuild');
  await build({
    entryPoints: [join(dirname(fileURLToPath(import.meta.url)), 'youtube.mjs')],
    outfile: join(out, 'youtube.js'),
    bundle: true,
    minify: true,
    format: 'esm',
    platform: 'neutral',
    mainFields: ['module', 'main'],
    conditions: ['browser'],
    legalComments: 'inline',
  });
  console.log('  youtube.js');
}

async function main() {
  if (process.env.MELODY_SKIP_TOOLS === '1') return console.log('fetch-tools: skipped');
  const platform = process.env.TAURI_ENV_PLATFORM ?? '';
  if (platform === 'android' || platform === 'ios')
    return console.log('fetch-tools: not needed on mobile');
  const triple = process.env.TAURI_ENV_TARGET_TRIPLE || hostTriple();
  const p = plan(triple);
  if (!p) return console.log(`fetch-tools: no tools for ${triple}`);

  mkdirSync(out, { recursive: true });
  await bundleYoutube();
  const stamp = join(out, '.stamp');
  const today = `${triple} ${new Date().toISOString().slice(0, 10)}`;
  const names = [p.zipped ? 'yt-dlp.zip' : 'yt-dlp', ...p.deno.map(([, n]) => n)];
  if (
    existsSync(stamp) &&
    readFileSync(stamp, 'utf8') === today &&
    names.every((n) => existsSync(join(out, n)))
  )
    return console.log('fetch-tools: already downloaded today');

  console.log(`fetch-tools: yt-dlp and Deno for ${triple}`);
  const ytdir = join(out, 'yt-dlp');
  rmSync(ytdir, { recursive: true, force: true });
  rmSync(join(out, 'yt-dlp.exe'), { force: true });
  rmSync(join(out, 'yt-dlp.zip'), { force: true });
  const zip = await verified(`${YT}/${p.ytdlp}`, `${YT}/SHA2-256SUMS`, p.ytdlp);
  if (p.zipped) {
    save('yt-dlp.zip', zip);
  } else {
    unzip(zip, ytdir);
    for (const f of readdirSync(ytdir))
      if (f.startsWith('yt-dlp')) chmodSync(join(ytdir, f), 0o755);
  }
  console.log(`  yt-dlp${p.zipped ? '.zip' : '/'} (${(zip.length / 1e6).toFixed(1)} MB zipped)`);
  for (const [t, name] of p.deno) {
    const zip = `deno-${t}.zip`;
    const data = await verified(`${DENO}/${zip}`, `${DENO}/${zip}.sha256sum`, zip);
    save(name, unzipDeno(data, name.endsWith('.exe') ? 'deno.exe' : 'deno'));
  }
  writeFileSync(stamp, today);
}

main().catch((e) => {
  console.error(`fetch-tools failed: ${e.message}`);
  process.exit(1);
});
