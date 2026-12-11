<script lang="ts">
  import { api, revealFile, isTauri, type Track } from '../api';
  import { library, toast } from '../state.svelte';
  import { player } from '../player.svelte';
  import { formatTime, plural } from '../format';
  import { Loader } from '../loader.svelte';
  import Status from '../components/Status.svelte';

  const groups = new Loader<Track[][]>();
  const load = () => groups.run(() => api.findDuplicates());
  load();

  async function remove(t: Track) {
    await api.removeFromLibrary([t.id]);
    await library.refresh();
    toast(`Removed "${t.title}" from the library`);
    load();
  }

  const fileType = (t: Track) => {
    const ext = t.uri.split('.').pop() ?? '';
    return /^[a-z0-9]{2,5}$/i.test(ext) ? ext.toUpperCase() : '';
  };
</script>

<div class="page">
  <header class="page-head">
    <div>
      <h1>Duplicates</h1>
      <p class="muted">
        Songs with the same title and artist and almost the same length. Removing one only takes it
        out of Melody; the file stays on disk.
      </p>
    </div>
  </header>
  <Status
    loading={groups.loading}
    error={groups.error}
    empty={!!groups.data && !groups.data.length}
    emptyText="No duplicates found."
    retry={load}
  />
  {#if groups.data && !groups.loading}
    <p class="muted">{plural(groups.data.length, 'group')}</p>
    {#each groups.data as g}
      <section>
        <h3>{g[0].artist} – {g[0].title}</h3>
        {#each g as t (t.id)}
          <div class="row">
            <button class="btn small" onclick={() => player.playTracks([t])}>Play</button>
            <span class="type">{t.source === 'local' ? fileType(t) : t.source}</span>
            <span class="where" title={t.uri}>{t.source === 'local' ? t.uri : t.album}</span>
            <span class="muted">{formatTime(t.duration)} · {plural(t.play_count, 'play')}</span>
            {#if isTauri && t.source === 'local'}
              <button class="btn small" onclick={() => revealFile(t.uri)}>Show file</button>
            {/if}
            <button class="btn small danger" onclick={() => remove(t)}>Remove</button>
          </div>
        {/each}
      </section>
    {/each}
  {/if}
</div>

<style>
  section {
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 10px 14px;
    margin-bottom: 10px;
    background: var(--card);
  }
  h3 {
    margin: 0 0 6px;
    font-size: 0.95em;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 4px 0;
    font-size: 0.88em;
  }
  .type {
    font-weight: 700;
    min-width: 44px;
  }
  .where {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--muted);
  }
</style>
