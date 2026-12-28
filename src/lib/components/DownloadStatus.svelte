<script lang="ts">
  // What to know about the downloads of some songs: a pause, and songs that are left out.
  import type { Track } from '../api';
  import { canDownload, downloads } from '../downloads.svelte';
  import { plural } from '../format';
  import { net } from '../net.svelte';

  /** null: all downloads. */
  let { tracks }: { tracks: Track[] | null } = $props();

  let uris = $derived(tracks && new Set(tracks.map((t) => t.uri)));
  let failed = $derived(downloads.failed.filter((f) => !uris || uris.has(f.track.uri)));
  let down = $derived(tracks && downloads.of(tracks));
  let coming = $derived(down ? down.busy : downloads.busy.size);
  // Only said once some are downloaded: before that nobody asked.
  let without = $derived(
    tracks && down && (down.done || down.busy)
      ? tracks.filter((t) => t.source !== 'local' && !canDownload(t) && !downloads.has(t)).length
      : 0,
  );
</script>

{#if coming && (downloads.paused || net.waits || !tracks)}
  <div class="note">
    <p>
      {#if net.waits}
        {plural(coming, 'song')} left. Downloads go on once you are on Wi-Fi.
      {:else if downloads.paused}
        {plural(coming, 'song')} left. Downloads are paused and go on by themselves.
        <span class="muted">{downloads.paused}</span>
      {:else}
        Downloading {plural(coming, 'song')}…
      {/if}
    </p>
    {#if downloads.paused && !net.waits}
      <button class="btn" onclick={() => downloads.resume()}>Try now</button>
    {/if}
    {#if !tracks}
      <button class="btn" onclick={() => downloads.stop(downloads.coming())}>Stop</button>
    {/if}
  </div>
{/if}
{#if failed.length}
  <div class="note">
    <details>
      <summary>{plural(failed.length, 'song')} couldn't be downloaded</summary>
      <ul>
        {#each failed as f (f.track.uri)}
          <li>
            {f.track.title} <span class="muted">{f.track.artist}</span><br />
            <span class="muted">{f.why}</span>
          </li>
        {/each}
      </ul>
    </details>
    <button class="btn" onclick={() => downloads.add(failed.map((f) => f.track))}>Try again</button>
  </div>
{/if}
{#if down?.files && (down.done || down.busy)}
  <p class="note muted">
    {down.files === 1 ? '1 song is' : `${down.files} songs are`} already on this device as a file, so
    there is no download for {down.files === 1 ? 'it' : 'them'}.
  </p>
{/if}
{#if without}
  <p class="note muted">
    {plural(without, 'song')} here can't be downloaded, because only songs from YouTube can.
  </p>
{/if}

<style>
  .note {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    justify-content: space-between;
    margin: 0 0 16px;
    font-size: 13px;
  }
  .note p {
    margin: 0;
    flex: 1;
  }
  details {
    flex: 1;
    min-width: 0;
  }
  summary {
    cursor: pointer;
    padding: 6px 0;
  }
  ul {
    margin: 8px 0 0;
    padding: 0;
    list-style: none;
    max-height: 40vh;
    overflow-y: auto;
  }
  li {
    padding: 6px 0;
    overflow-wrap: anywhere;
  }
</style>
