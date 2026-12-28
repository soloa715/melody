<script lang="ts">
  import { deck } from '../deck.svelte';
  import { player } from '../player.svelte';
  import { library } from '../state.svelte';
  import { formatTotal, plural } from '../format';
  import TrackList from '../components/TrackList.svelte';
  import Icon from '../components/Icon.svelte';
  import Empty from './Empty.svelte';

  type Sort = 'artist' | 'title' | 'album' | 'added' | 'plays';
  // Much faster than localeCompare for thousands of songs.
  const order = new Intl.Collator();
  let sort = $state<Sort>('artist');
  let filter = $state('');

  let tracks = $derived.by(() => {
    const f = filter.trim().toLowerCase();
    let list = f
      ? library.tracks.filter((t) => `${t.title} ${t.artist} ${t.album}`.toLowerCase().includes(f))
      : library.tracks.slice();
    const by =
      (k: (t: (typeof list)[0]) => string | number) =>
      (a: (typeof list)[0], b: (typeof list)[0]) => {
        const x = k(a);
        const y = k(b);
        return typeof x === 'number' ? (y as number) - x : order.compare(x, y as string);
      };
    if (sort === 'title') list.sort(by((t) => t.title));
    else if (sort === 'album') list.sort(by((t) => t.album));
    else if (sort === 'added') list.sort(by((t) => t.date_added));
    else if (sort === 'plays') list.sort(by((t) => t.play_count));
    return list;
  });
  let total = $derived(tracks.reduce((s, t) => s + t.duration, 0));
</script>

<div class="page">
  <header class="page-head">
    <div>
      <h1>Songs</h1>
      <p class="muted">{plural(tracks.length, 'song')} · {formatTotal(total)}</p>
    </div>
    <div class="actions">
      <input class="filter" placeholder="Filter" bind:value={filter} />
      <select bind:value={sort} aria-label="Sort by">
        <option value="artist">Artist</option>
        <option value="title">Title</option>
        <option value="album">Album</option>
        <option value="added">Recently added</option>
        <option value="plays">Most played</option>
      </select>
      <button
        class="btn primary"
        disabled={!tracks.length}
        onclick={() => player.playTracks(tracks)}
      >
        <Icon name="play" size={16} /> Play
      </button>
      <button
        class="btn"
        disabled={!tracks.length}
        onclick={() => {
          if (!deck.shuffle) deck.toggleShuffle();
          player.playTracks(tracks, Math.floor(Math.random() * tracks.length));
        }}
      >
        <Icon name="shuffle" size={16} /> Shuffle
      </button>
    </div>
  </header>
  {#if !library.tracks.length}
    <Empty />
  {:else}
    <TrackList {tracks} />
  {/if}
</div>
