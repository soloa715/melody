<script lang="ts">
  import { api, type Track } from '../api';
  import { nav, toast } from '../state.svelte';
  import { Loader } from '../loader.svelte';
  import { video, playOutsideLink } from '../outside.svelte';
  import TrackList from '../components/TrackList.svelte';
  import Status from '../components/Status.svelte';
  import Icon from '../components/Icon.svelte';
  import YtdlpSetup from '../components/YtdlpSetup.svelte';
  import OnlineSearch from './OnlineSearch.svelte';
  import { ytdlp } from '../ytdlp.svelte';

  let key = $state<string | null>(null);
  let keyInput = $state('');
  let query = $state('');
  const list = new Loader<Track[]>();
  let title = $state('Popular music videos');
  const region = (navigator.language.split('-')[1] ?? '').toUpperCase();

  const popular = () => {
    title = 'Popular music videos';
    list.run(() => api.youtubePopular(region));
  };

  api.youtubeKey().then((k) => {
    key = k;
    if (k) popular();
  });

  async function saveKey(e: SubmitEvent) {
    e.preventDefault();
    const k = keyInput.trim();
    if (!k) return;
    await api.setYoutubeKey(k);
    key = k;
    toast('YouTube is ready');
    popular();
  }

  let link = $state('');
  async function pasteLink(e: SubmitEvent) {
    e.preventDefault();
    if (await playOutsideLink(link)) link = '';
    else toast("That isn't a YouTube link", 'error');
  }

  async function search(e: SubmitEvent) {
    e.preventDefault();
    const q = query.trim();
    if (!q) return popular();
    if (/^https?:\/\//i.test(q)) {
      if (!(await playOutsideLink(q))) toast("That isn't a YouTube link", 'error');
      return;
    }
    title = `Results for "${q}"`;
    list.run(() => api.youtubeSearch(q));
  }
</script>

{#if ytdlp.ready}
  <OnlineSearch site="youtube" />
{:else}
  <div class="page">
    <YtdlpSetup />
    <header class="page-head">
      <div>
        <h1>YouTube</h1>
        <p class="muted">
          Music videos in YouTube's own player. Keep the video window open while it plays; YouTube
          may show ads.
        </p>
      </div>
      {#if key}
        <form class="actions" onsubmit={search}>
          <label class="searchbox">
            <Icon name="search" size={16} />
            <input placeholder="Search YouTube or paste a link" bind:value={query} />
          </label>
        </form>
      {/if}
    </header>

    {#if key === ''}
      <form class="paste" onsubmit={pasteLink}>
        <h2>Play a YouTube link</h2>
        <p class="muted">No key needed: paste any YouTube or YouTube Music video link.</p>
        <div class="row">
          <input
            placeholder="https://www.youtube.com/watch?v=…"
            bind:value={link}
            aria-label="YouTube link"
          />
          <button class="btn primary" type="submit" disabled={!link.trim()}>Play</button>
        </div>
      </form>
      <h2>Search YouTube</h2>
      <form class="setup" onsubmit={saveKey}>
        <p>YouTube search needs a free API key from Google. It takes about two minutes:</p>
        <ol>
          <li>
            Open the
            <a
              href="https://console.cloud.google.com/apis/library/youtube.googleapis.com"
              target="_blank"
              rel="noreferrer">YouTube Data API page</a
            >, sign in, create a project if asked, and click <b>Enable</b>.
          </li>
          <li>
            Go to <a
              href="https://console.cloud.google.com/apis/credentials"
              target="_blank"
              rel="noreferrer">Credentials</a
            >, click <b>Create credentials → API key</b>, and copy it.
          </li>
          <li>Paste it here. It stays on this computer.</li>
        </ol>
        <div class="row">
          <input placeholder="API key" bind:value={keyInput} aria-label="YouTube API key" />
          <button class="btn primary" type="submit">Save</button>
        </div>
        <p class="muted small">
          The free key allows about 100 searches a day. Without a key you can still paste YouTube
          links in <button class="linkish" onclick={() => nav.go({ name: 'import' })}
            >Import &amp; links</button
          >.
        </p>
      </form>
    {:else if key}
      <h2>{title}</h2>
      <Status
        loading={list.loading}
        error={list.error}
        empty={!!list.data && !list.data.length}
        retry={popular}
      />
      {#if list.data && !list.loading}
        <TrackList tracks={list.data} showAlbum={false} alone />
      {/if}
      {#if video.src}<div class="spacer"></div>{/if}
    {/if}
  </div>
{/if}

<style>
  .paste {
    max-width: 600px;
    margin-bottom: 28px;
  }
  .setup {
    max-width: 600px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .setup a,
  .linkish {
    color: var(--accent);
  }
  .linkish {
    text-decoration: underline;
  }
  ol {
    margin: 0;
    padding-left: 20px;
    line-height: 1.7;
  }
  .row {
    display: flex;
    gap: 8px;
  }
  .row input {
    flex: 1;
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 10px;
  }
  .small {
    font-size: 0.85em;
  }
  .spacer {
    height: 240px;
  }
</style>
