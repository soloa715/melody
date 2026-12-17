<script lang="ts">
  // Draws the music from the player's analyser node: bars, a waveform or a ring.
  import { player } from '../player.svelte';

  let { mode }: { mode: 'bars' | 'wave' | 'circle' } = $props();
  let canvas: HTMLCanvasElement | undefined = $state();

  $effect(() => {
    const c = canvas;
    if (!c) return;
    const g = c.getContext('2d');
    if (!g) return;
    let raf = 0;
    let freq = new Uint8Array(0);
    let wave = new Uint8Array(0);
    const accent = () => getComputedStyle(c).getPropertyValue('--accent').trim() || '#f0b44c';

    const draw = () => {
      raf = requestAnimationFrame(draw);
      const dpr = window.devicePixelRatio || 1;
      const w = c.clientWidth * dpr;
      const h = c.clientHeight * dpr;
      if (c.width !== w || c.height !== h) {
        c.width = w;
        c.height = h;
      }
      g.clearRect(0, 0, w, h);
      const an = player.analyser;
      if (!an || !player.playing) return;
      if (freq.length !== an.frequencyBinCount) {
        freq = new Uint8Array(an.frequencyBinCount);
        wave = new Uint8Array(an.fftSize);
      }
      const color = accent();
      g.fillStyle = color;
      g.strokeStyle = color;
      if (mode === 'wave') {
        an.getByteTimeDomainData(wave);
        g.lineWidth = 3 * dpr;
        g.beginPath();
        for (let i = 0; i < wave.length; i++) {
          const x = (i / (wave.length - 1)) * w;
          const y = (wave[i] / 255) * h;
          if (i) g.lineTo(x, y);
          else g.moveTo(x, y);
        }
        g.stroke();
        return;
      }
      an.getByteFrequencyData(freq);
      // Log-spaced buckets so bass doesn't take up half the picture.
      const n = mode === 'circle' ? 96 : 64;
      const max = freq.length * 0.7;
      const level = (i: number) => {
        const a = Math.floor(Math.pow(max, i / n));
        const b = Math.max(a + 1, Math.floor(Math.pow(max, (i + 1) / n)));
        let s = 0;
        for (let k = a; k < b; k++) s += freq[k];
        return s / (b - a) / 255;
      };
      if (mode === 'bars') {
        const bw = w / n;
        for (let i = 0; i < n; i++) {
          const v = level(i);
          const bh = Math.max(2 * dpr, v * v * h);
          g.globalAlpha = 0.35 + v * 0.65;
          g.fillRect(i * bw + bw * 0.15, h - bh, bw * 0.7, bh);
        }
        g.globalAlpha = 1;
      } else {
        const cx = w / 2;
        const cy = h / 2;
        const r = Math.min(w, h) * 0.28;
        g.lineWidth = Math.max(2, (2 * Math.PI * r) / n / 2);
        g.lineCap = 'round';
        for (let i = 0; i < n; i++) {
          const v = level(i);
          const ang = (i / n) * Math.PI * 2 - Math.PI / 2;
          const len = r * 0.08 + v * v * r * 0.9;
          g.globalAlpha = 0.4 + v * 0.6;
          g.beginPath();
          g.moveTo(cx + Math.cos(ang) * r, cy + Math.sin(ang) * r);
          g.lineTo(cx + Math.cos(ang) * (r + len), cy + Math.sin(ang) * (r + len));
          g.stroke();
        }
        g.globalAlpha = 1;
      }
    };
    draw();
    return () => cancelAnimationFrame(raf);
  });
</script>

<canvas bind:this={canvas} class="viz {mode}" aria-hidden="true"></canvas>

<style>
  .viz {
    position: absolute;
    left: 0;
    right: 0;
    bottom: 0;
    width: 100%;
    height: 38%;
    pointer-events: none;
    opacity: 0.45;
    z-index: 0;
  }
  .viz.circle {
    top: 0;
    height: 100%;
    opacity: 0.3;
  }
</style>
