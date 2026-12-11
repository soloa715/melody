<script lang="ts">
  // Any opened online item: album, artist, playlist, podcast, archive recording…
  import { api, type Page } from '../api';
  import { library, toast } from '../state.svelte';
  import { Loader } from '../loader.svelte';
  import Collection from './Collection.svelte';
  import ItemGrid from '../components/ItemGrid.svelte';
  import Status from '../components/Status.svelte';

  let {
    source,
    kind,
    id,
    title = '',
  }: { source: string; kind: string; id: string; title?: string } = $props();

  const page = new Loader<Page>();
  const load = () => page.run(() => api.openItem(source, kind, id));
  load();

  let p = $derived(page.data);
  let subscribed = $derived(library.podcasts.some((x) => x.id === id));
  let serverName = $derived(library.servers.find((s) => s.id === source)?.name);
  let kindLabel = $derived(
    source === 'podcast'
      ? 'Podcast'
      : source === 'archive'
        ? 'Internet Archive'
        : `${kind[0].toUpperCase()}${kind.slice(1)}${serverName ? ` · ${serverName}` : source === 'audius' ? ' · Audius' : source === 'jamendo' ? ' · Jamendo' : ''}`,
  );

  async function toggleSub() {
    if (!p) return;
    const was = subscribed;
    if (was) await api.podcastUnsubscribe(id);
    else await api.podcastSubscribe(p.item);
    await library.refreshSources();
    toast(was ? 'Unsubscribed' : `Subscribed to ${p.item.title}`);
  }
</script>

{#if p && !page.loading}
  <Collection
    kind={kindLabel}
    title={p.item.title || title}
    subtitle={p.item.subtitle}
    art={p.item.art}
    seed={p.item.title}
    round={kind === 'artist'}
    tracks={p.tracks}
    unit={source === 'podcast' ? 'episode' : 'song'}
    numbered={kind === 'album' && source !== 'archive'}
    showAlbum={kind !== 'album' && source !== 'podcast'}
    empty={kind === 'artist' || (kind === 'folder' && !!p.items.length)
      ? ''
      : 'No playable tracks here.'}
  >
    {#snippet actions()}
      {#if source === 'podcast'}
        <button class="btn" class:primary={!subscribed} onclick={toggleSub}>
          {subscribed ? 'Subscribed ✓' : 'Subscribe'}
        </button>
      {/if}
    {/snippet}
  </Collection>
  {#if p.description}
    <div class="page desc"><p class="muted">{p.description}</p></div>
  {/if}
  {#if p.items.length}
    <div class="page more">
      <h2>{kind === 'artist' ? 'Albums' : 'More'}</h2>
      <ItemGrid items={p.items} small />
    </div>
  {/if}
{:else}
  <div class="page">
    <h1>{title}</h1>
    <Status loading={page.loading} error={page.error} retry={load} />
  </div>
{/if}

<style>
  .desc,
  .more {
    padding-top: 0;
  }
  .desc p {
    max-width: 800px;
    white-space: pre-line;
  }
</style>
