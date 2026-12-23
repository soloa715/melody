<script lang="ts">
  // The card that installs yt-dlp, or shows which one is in use and updates it.
  import { ytdlp } from '../ytdlp.svelte';
  import { isPhone } from '../api';

  let { compact = false }: { compact?: boolean } = $props();
  const s = $derived(ytdlp.status);
</script>

{#if !isPhone}
  <section class="card" class:compact>
    {#if !s}
      <p class="muted">Checking for yt-dlp…</p>
    {:else if !s.path && (s.installing || ytdlp.busy)}
      <div class="row">
        <span class="spin" aria-hidden="true"></span>
        <div class="grow">
          <b>Getting YouTube, SoundCloud and more ready…</b>
          <span class="muted small"
            >Downloading yt-dlp and Deno (about 90 MB). This happens once.</span
          >
        </div>
      </div>
    {:else if s.path}
      <div class="row">
        <div class="grow">
          <b>yt-dlp {s.version}</b>
          <span class="muted small">{s.managed ? 'installed by Melody' : s.path}</span>
          {#if !s.js_runtime}
            <p class="warn small">
              YouTube also needs Deno. Click <b>Install Melody's copy</b> to get both.
            </p>
          {/if}
        </div>
        <button class="btn" onclick={() => ytdlp.update()} disabled={ytdlp.busy}>
          {ytdlp.busy ? 'Updating…' : 'Update'}
        </button>
        {#if !s.managed && s.can_install}
          <button class="btn" onclick={() => ytdlp.install()} disabled={ytdlp.busy}
            >Install Melody's copy</button
          >
        {/if}
      </div>
    {:else}
      <h2>Turn on YouTube, SoundCloud and more</h2>
      <p>
        Melody uses <a href="https://github.com/yt-dlp/yt-dlp" target="_blank" rel="noreferrer"
          >yt-dlp</a
        >
        to play songs from YouTube, YouTube Music, SoundCloud, Bandcamp, Mixcloud and hundreds of other
        sites in its own player, with your equalizer, crossfade and queue. No accounts or API keys.
      </p>
      {#if s.can_install}
        <button class="btn primary" onclick={() => ytdlp.install()} disabled={ytdlp.busy}>
          {ytdlp.busy ? 'Downloading (about 90 MB)…' : 'Install yt-dlp'}
        </button>
        <p class="muted small">
          Downloads yt-dlp and Deno (which YouTube needs) from their official GitHub releases into
          Melody's data folder, checked against their published checksums.
        </p>
      {:else}
        <p class="muted">
          Install yt-dlp with your package manager, then pick it in Settings → Updates & playback.
        </p>
      {/if}
      {#if !compact}
        <p class="muted small">
          Playing songs this way goes against YouTube's and SoundCloud's terms of service. It's for
          your own listening; you decide whether to use it.
        </p>
      {/if}
    {/if}
  </section>
{/if}

<style>
  .card {
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 18px 20px;
    max-width: 680px;
    margin-bottom: 22px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .card.compact {
    padding: 0;
    border: 0;
    background: none;
    margin: 0 0 12px;
  }
  h2 {
    margin: 0;
  }
  p {
    margin: 0;
  }
  a {
    color: var(--accent);
  }
  .row {
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .grow {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }
  .grow span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .small {
    font-size: 0.85em;
  }
  .warn {
    color: var(--accent);
  }
  .btn.primary {
    align-self: flex-start;
  }
</style>
