<script lang="ts">
  // A smart playlist: rules on top (editable), matching songs below, updated live.
  import { api, type SmartRule, type SmartRules, type Track } from '../api';
  import { library, nav, toast } from '../state.svelte';
  import Collection from './Collection.svelte';
  import Icon from '../components/Icon.svelte';

  let { id }: { id: string } = $props();

  const FIELDS: [string, string, 'text' | 'num' | 'date' | 'bool'][] = [
    ['genre', 'Genre', 'text'],
    ['artist', 'Artist', 'text'],
    ['album', 'Album', 'text'],
    ['title', 'Title', 'text'],
    ['album_artist', 'Album artist', 'text'],
    ['year', 'Year', 'num'],
    ['play_count', 'Plays', 'num'],
    ['duration', 'Length (seconds)', 'num'],
    ['date_added', 'Added', 'date'],
    ['last_played', 'Last played', 'date'],
    ['favorite', 'Favorite', 'bool'],
    ['source', 'Source', 'text'],
  ];
  const OPS: Record<string, [string, string][]> = {
    text: [
      ['contains', 'contains'],
      ['not_contains', "doesn't contain"],
      ['is', 'is'],
      ['is_not', 'is not'],
      ['starts_with', 'starts with'],
    ],
    num: [
      ['gt', 'more than'],
      ['lt', 'less than'],
      ['eq', 'equals'],
    ],
    date: [
      ['within_days', 'in the last (days)'],
      ['not_within_days', 'not in the last (days)'],
    ],
    bool: [
      ['is_true', 'yes'],
      ['is_false', 'no'],
    ],
  };
  const SORTS: [string, string][] = [
    ['random', 'Random'],
    ['artist', 'Artist'],
    ['title', 'Title'],
    ['album', 'Album'],
    ['year', 'Newest year'],
    ['date_added', 'Recently added'],
    ['play_count', 'Most played'],
    ['last_played', 'Recently played'],
  ];
  const kindOf = (f: string) => FIELDS.find((x) => x[0] === f)?.[2] ?? 'text';

  const existing = library.smart.find((p) => p.id === id);
  let name = $state(existing?.name ?? 'New smart playlist');
  let rules = $state<SmartRules>(
    existing
      ? structuredClone($state.snapshot(existing.rules) as SmartRules)
      : {
          mode: 'all',
          rules: [{ field: 'genre', op: 'contains', value: '' }],
          sort: 'random',
          limit: 100,
        },
  );
  let editing = $state(!existing);
  let tracks = $state<Track[]>([]);
  let error = $state<string | null>(null);
  let timer: ReturnType<typeof setTimeout>;

  // Preview the songs whenever the rules change.
  $effect(() => {
    const r = $state.snapshot(rules) as SmartRules;
    void library.version;
    clearTimeout(timer);
    timer = setTimeout(async () => {
      // Skip rules still waiting for a value.
      const ready = {
        ...r,
        rules: r.rules.filter((x) => kindOf(x.field) === 'bool' || x.value.trim() !== ''),
      };
      try {
        tracks = await api.smartTracks(ready);
        error = null;
      } catch (e) {
        error = String(e);
      }
    }, 250);
  });

  function setField(rule: SmartRule, field: string) {
    const k = kindOf(field);
    rule.field = field;
    rule.op = OPS[k][0][0];
    if (k === 'bool') rule.value = '';
  }

  async function save() {
    const saved = await api.saveSmartPlaylist({
      id: existing?.id ?? '',
      name,
      rules: {
        ...rules,
        rules: rules.rules.filter((x) => kindOf(x.field) === 'bool' || x.value.trim() !== ''),
      },
    });
    await library.refreshPlaylists();
    editing = false;
    toast(`Saved ${saved.name}`);
    if (!existing) nav.go({ name: 'smart', id: saved.id });
  }

  async function remove() {
    if (!existing) return nav.back();
    await api.deleteSmartPlaylist(existing.id);
    await library.refreshPlaylists();
    toast(`Deleted ${existing.name}`);
    nav.go({ name: 'home' });
  }
</script>

{#if editing}
  <div class="editor">
    <input class="name" bind:value={name} aria-label="Playlist name" />
    <div class="line">
      Songs that match
      <select bind:value={rules.mode} aria-label="Match mode">
        <option value="all">all</option>
        <option value="any">any</option>
      </select>
      of these rules:
    </div>
    {#each rules.rules as rule, i}
      <div class="rule">
        <select
          value={rule.field}
          onchange={(e) => setField(rule, e.currentTarget.value)}
          aria-label="Field"
        >
          {#each FIELDS as [f, l]}<option value={f}>{l}</option>{/each}
        </select>
        <select bind:value={rule.op} aria-label="Condition">
          {#each OPS[kindOf(rule.field)] as [o, l]}<option value={o}>{l}</option>{/each}
        </select>
        {#if kindOf(rule.field) !== 'bool'}
          <input
            bind:value={rule.value}
            aria-label="Value"
            inputmode={kindOf(rule.field) === 'text' ? 'text' : 'numeric'}
            placeholder={kindOf(rule.field) === 'date' ? '30' : ''}
          />
        {/if}
        <button
          class="icon"
          aria-label="Remove rule"
          onclick={() => rules.rules.splice(i, 1)}
          disabled={rules.rules.length === 1}><Icon name="close" size={16} /></button
        >
      </div>
    {/each}
    <div class="line">
      <button
        class="btn small"
        onclick={() => rules.rules.push({ field: 'artist', op: 'contains', value: '' })}
        ><Icon name="plus" size={14} /> Add rule</button
      >
      <span class="spacer"></span>
      Order
      <select bind:value={rules.sort} aria-label="Order">
        {#each SORTS as [s, l]}<option value={s}>{l}</option>{/each}
      </select>
      Limit
      <input
        class="limit"
        type="number"
        min="0"
        max="5000"
        bind:value={rules.limit}
        aria-label="Limit (0 for no limit)"
      />
    </div>
    {#if error}<p class="error">{error}</p>{/if}
    <div class="line">
      <button class="btn primary" onclick={save}>Save</button>
      {#if existing}<button class="btn" onclick={() => (editing = false)}>Cancel</button>{/if}
    </div>
  </div>
{/if}

<Collection
  kind="Smart playlist"
  title={editing ? name : (existing?.name ?? name)}
  seed={name}
  {tracks}
  empty="No songs match these rules yet."
>
  {#snippet actions()}
    {#if !editing}<button class="btn" onclick={() => (editing = true)}>Edit rules</button>{/if}
    <button class="btn danger" onclick={remove}>{existing ? 'Delete' : 'Discard'}</button>
  {/snippet}
</Collection>

<style>
  .editor {
    margin: 24px 32px 0;
    padding: 16px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: var(--card);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .name {
    font-size: 1.3em;
    font-weight: 700;
    background: transparent;
    border: none;
    border-bottom: 1px solid var(--border);
    padding: 4px 0;
    color: inherit;
  }
  .line,
  .rule {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .spacer {
    flex: 1;
  }
  select,
  input {
    background: var(--bg);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 7px;
    color: inherit;
  }
  .rule input {
    flex: 1;
    min-width: 120px;
  }
  .limit {
    width: 80px;
  }
  .error {
    color: var(--danger);
    margin: 0;
  }
</style>
