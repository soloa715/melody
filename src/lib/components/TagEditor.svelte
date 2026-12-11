<script lang="ts">
  // Edits tags of one or more local songs. With several songs, fields that differ
  // start empty and are only written if you type something.
  import { api, type TagEdit, type Track } from '../api';
  import { library, tagEditor, toast } from '../state.svelte';
  import { player } from '../player.svelte';

  type Field = keyof TagEdit;
  const FIELDS: [Field, string, keyof Track][] = [
    ['title', 'Title', 'title'],
    ['artist', 'Artist', 'artist'],
    ['album', 'Album', 'album'],
    ['album_artist', 'Album artist', 'album_artist'],
    ['genre', 'Genre', 'genre'],
    ['year', 'Year', 'year'],
    ['track_number', 'Track', 'track_number'],
    ['disc_number', 'Disc', 'disc_number'],
  ];

  let tracks = $derived(tagEditor.tracks);
  let many = $derived(tracks.length > 1);
  let initial = $state<Record<string, string>>({});
  let values = $state<Record<string, string>>({});
  let mixed = $state<Record<string, boolean>>({});
  let saving = $state(false);

  $effect(() => {
    const ts = tagEditor.tracks;
    const init: Record<string, string> = {};
    const mix: Record<string, boolean> = {};
    for (const [f, , key] of FIELDS) {
      const vals = new Set(ts.map((t) => (t[key] ?? '').toString()));
      mix[f] = vals.size > 1;
      init[f] = vals.size === 1 ? [...vals][0] : '';
    }
    initial = init;
    values = { ...init };
    mixed = mix;
  });

  async function save(e: SubmitEvent) {
    e.preventDefault();
    const edit: TagEdit = {};
    for (const [f] of FIELDS) {
      const v = values[f] ?? '';
      // Unchanged fields (and untouched mixed fields) are left alone.
      if (v === initial[f]) continue;
      if (mixed[f] && v === '') continue;
      edit[f] = v;
    }
    if (!Object.keys(edit).length) return tagEditor.close();
    saving = true;
    try {
      const updated = await api.editTags(
        tracks.map((t) => t.id),
        edit,
      );
      for (const u of updated) player.patchTrack(u.id, u);
      await library.refresh();
      toast(updated.length > 1 ? `Saved ${updated.length} songs` : `Saved "${updated[0]?.title}"`);
      tagEditor.close();
    } catch (err) {
      toast(String(err), 'error');
    } finally {
      saving = false;
    }
  }
</script>

{#if tracks.length}
  <div class="backdrop" role="presentation" onclick={() => tagEditor.close()}></div>
  <div class="dialog" role="dialog" aria-modal="true" aria-label="Edit song info">
    <form onsubmit={save}>
      <h2>{many ? `Edit ${tracks.length} songs` : 'Edit song info'}</h2>
      {#if !many}<p class="path">{tracks[0].uri}</p>{/if}
      <div class="grid">
        {#each FIELDS as [f, label]}
          <label class:short={['year', 'track_number', 'disc_number'].includes(f)}>
            <span>{label}</span>
            <input
              bind:value={values[f]}
              placeholder={mixed[f] ? 'Different values (unchanged)' : ''}
              inputmode={['year', 'track_number', 'disc_number'].includes(f) ? 'numeric' : 'text'}
            />
          </label>
        {/each}
      </div>
      <p class="muted small">Changes are written into the music files.</p>
      <div class="row">
        <button type="button" class="btn" onclick={() => tagEditor.close()}>Cancel</button>
        <button type="submit" class="btn primary" disabled={saving}
          >{saving ? 'Saving…' : 'Save'}</button
        >
      </div>
    </form>
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.5);
    z-index: 90;
  }
  .dialog {
    position: fixed;
    z-index: 91;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    width: min(560px, calc(100vw - 32px));
    background: var(--side);
    border: 1px solid var(--border);
    border-radius: 14px;
    padding: 20px;
    box-shadow: 0 20px 60px rgb(0 0 0 / 0.5);
  }
  h2 {
    margin: 0 0 4px;
  }
  .path {
    color: var(--muted);
    font-size: 0.78em;
    word-break: break-all;
    margin: 0 0 12px;
  }
  .grid {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 10px;
  }
  label {
    grid-column: span 3;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  label.short {
    grid-column: span 1;
  }
  label span {
    font-size: 0.8em;
    color: var(--muted);
  }
  input {
    width: 100%;
    box-sizing: border-box;
    min-width: 0;
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 8px;
    color: inherit;
  }
  .row {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .small {
    font-size: 0.8em;
  }
</style>
