<script lang="ts">
  // Shared layout for album, artist, playlist and favorites pages.
  import type { Snippet } from 'svelte';
  import type { Track } from '../api';
  import { downloads } from '../downloads.svelte';
  import { recents } from '../recents.svelte';
  import { menu, nav, type MenuItem } from '../state.svelte';
  import { deck } from '../deck.svelte';
  import { player } from '../player.svelte';
  import { formatTotal, plural } from '../format';
  import Cover from '../components/Cover.svelte';
  import DownloadStatus from '../components/DownloadStatus.svelte';
  import Icon from '../components/Icon.svelte';
  import TrackList from '../components/TrackList.svelte';

  let {
    kind,
    title,
    subtitle = '',
    art = null,
    seed = title,
    round = false,
    tracks,
    numbered = false,
    showAlbum = true,
    extraMenu,
    actions,
    empty = 'Nothing here yet.',
    unit = 'song',
    keepId,
    onCover,
    allDownloads = false,
  }: {
    kind: string;
    title: string;
    subtitle?: string;
    art?: string | null;
    seed?: string;
    round?: boolean;
    tracks: Track[];
    numbered?: boolean;
    showAlbum?: boolean;
    extraMenu?: (t: Track[], index: number) => MenuItem[];
    actions?: Snippet;
    empty?: string;
    unit?: string;
    /** A playlist that can stay downloaded, with the songs it gets later. */
    keepId?: string;
    /** Lets the user choose the cover. */
    onCover?: () => void;
    /** Tells how all downloads are going, not only the ones of these songs. */
    allDownloads?: boolean;
  } = $props();

  // Home offers to go on with it.
  const played = () => {
    const route = $state.snapshot(nav.route);
    if (['playlist', 'smart', 'album', 'artist', 'item'].includes(route.name))
      recents.add({ route, title, kind: kind.split(' · ')[0], art, round });
  };

  let total = $derived(tracks.reduce((s, t) => s + t.duration, 0));

  type Sort = '' | 'title' | 'artist' | 'album' | 'duration';
  let filter = $state('');
  let sort = $state<Sort>('');
  let shown = $derived.by(() => {
    const f = filter.trim().toLowerCase();
    const list = tracks.filter(
      (t) => !f || `${t.title} ${t.artist} ${t.album}`.toLowerCase().includes(f),
    );
    if (sort === 'duration') list.sort((a, b) => a.duration - b.duration);
    else if (sort) {
      const by = sort;
      list.sort((a, b) => a[by].localeCompare(b[by]));
    }
    return list;
  });
  // Moving and removing go by the place in the whole list.
  let menuFor = $derived(
    extraMenu &&
      ((picked: Track[], index: number) =>
        extraMenu(picked, filter.trim() || sort ? tracks.indexOf(shown[index]) : index)),
  );

  let down = $derived(downloads.of(tracks));
  function download(e: MouseEvent) {
    if (down.busy) {
      downloads.stop(tracks);
      if (keepId) downloads.keep(keepId, false);
    } else if (down.done === down.all) {
      menu.show(e, [
        {
          label: 'Remove downloads',
          action: () => {
            if (keepId) downloads.keep(keepId, false);
            downloads.remove(tracks);
          },
        },
      ]);
    } else {
      if (keepId) downloads.keep(keepId, true);
      downloads.add(tracks);
    }
  }
</script>

<div class="page">
  <header class="hero">
    {#if onCover}
      <button class="hero-art" title="Choose a cover" aria-label="Choose a cover" onclick={onCover}>
        <Cover {art} {seed} {round} radius="10px" />
        <span class="change"><Icon name="edit" size={18} /></span>
      </button>
    {:else}
      <div class="hero-art"><Cover {art} {seed} {round} radius="10px" /></div>
    {/if}
    <div class="hero-info">
      <span class="kind">{kind}</span>
      <h1>{title}</h1>
      <p class="muted">
        {[subtitle, plural(tracks.length, unit), formatTotal(total)].filter(Boolean).join(' · ')}
      </p>
      <div class="actions">
        <button
          class="btn primary"
          disabled={!tracks.length}
          onclick={() => (played(), player.playTracks(tracks))}
        >
          <Icon name="play" size={16} /> Play
        </button>
        <button
          class="btn"
          disabled={!tracks.length}
          onclick={() => {
            played();
            if (!deck.shuffle) deck.toggleShuffle();
            player.playTracks(tracks, Math.floor(Math.random() * tracks.length));
          }}
        >
          <Icon name="shuffle" size={16} /> Shuffle
        </button>
        <button class="btn" disabled={!tracks.length} onclick={() => player.addToQueue(tracks)}>
          <Icon name="queue" size={16} /> Add to queue
        </button>
        {#if down.all}
          <button
            class="btn"
            title={down.busy
              ? 'Stop downloading'
              : keepId
                ? 'Plays without internet. Songs added later are downloaded too.'
                : 'Plays without internet'}
            onclick={download}
          >
            <Icon
              name={down.busy ? 'close' : down.done === down.all ? 'downloaded' : 'download'}
              size={16}
            />
            {down.busy
              ? `Downloading ${down.done + down.files + 1} of ${down.all + down.files}`
              : down.done === down.all
                ? 'Downloaded'
                : down.done
                  ? `Download ${down.all - down.done} more`
                  : 'Download'}
          </button>
        {/if}
        {@render actions?.()}
      </div>
    </div>
  </header>
  <DownloadStatus tracks={allDownloads ? null : tracks} />
  {#if tracks.length}
    {#if tracks.length > 9}
      <div class="find">
        <label class="searchbox">
          <Icon name="search" size={16} />
          <input placeholder="Find in {title}" bind:value={filter} />
        </label>
        <select bind:value={sort} aria-label="Sort by">
          <option value="">In order</option>
          <option value="title">Title</option>
          <option value="artist">Artist</option>
          <option value="album">Album</option>
          <option value="duration">Length</option>
        </select>
      </div>
    {/if}
    {#if shown.length}
      <TrackList
        tracks={shown}
        numbered={numbered && !sort}
        {showAlbum}
        showArt={!numbered}
        extraMenu={menuFor}
        onplay={played}
      />
    {:else}
      <p class="muted pad">No song here matches “{filter}”.</p>
    {/if}
  {:else}
    <p class="muted pad">{empty}</p>
  {/if}
</div>

<style>
  .hero {
    display: flex;
    gap: 28px;
    align-items: flex-end;
    margin-bottom: 24px;
  }
  .hero-art {
    width: 200px;
    flex-shrink: 0;
  }
  .hero-art {
    position: relative;
  }
  .change {
    position: absolute;
    right: 8px;
    bottom: 8px;
    display: grid;
    padding: 7px;
    border-radius: 50%;
    color: #fff;
    background: rgb(0 0 0 / 0.6);
    opacity: 0;
    transition: opacity 0.15s;
  }
  button.hero-art:hover .change,
  button.hero-art:focus-visible .change {
    opacity: 1;
  }
  @media (pointer: coarse) {
    .change {
      opacity: 0.85;
    }
  }
  .hero-info {
    min-width: 0;
  }
  .kind {
    text-transform: uppercase;
    font-size: 0.72em;
    letter-spacing: 0.12em;
    color: var(--muted);
  }
  h1 {
    margin: 4px 0;
    font-size: clamp(1.6em, 4vw, 3em);
    line-height: 1.1;
    overflow-wrap: anywhere;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-top: 12px;
  }
  .find {
    display: flex;
    gap: 8px;
    margin-bottom: 12px;
  }
  .find .searchbox {
    flex: 1;
    max-width: 340px;
    min-width: 0;
  }
  .pad {
    padding: 20px 12px;
  }
  @media (max-width: 700px) {
    .hero {
      flex-direction: column;
      align-items: center;
      text-align: center;
      gap: 16px;
      padding-top: 6px;
    }
    .hero-art {
      width: min(56vw, 230px);
    }
    .hero-info {
      width: 100%;
    }
    .actions {
      justify-content: center;
    }
  }
</style>
