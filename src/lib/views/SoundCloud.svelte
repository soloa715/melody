<script lang="ts">
  import { toast } from '../state.svelte';
  import {
    soundcloud,
    forgetSoundCloud,
    playOutsideLink,
    soundcloudLinks,
  } from '../outside.svelte';
  import Icon from '../components/Icon.svelte';
  import YtdlpSetup from '../components/YtdlpSetup.svelte';
  import OnlineSearch from './OnlineSearch.svelte';
  import { ytdlp } from '../ytdlp.svelte';

  let link = $state('');

  async function play(e: SubmitEvent) {
    e.preventDefault();
    const url = link.trim();
    if (!url) return;
    if (!/soundcloud\.com\//i.test(url) || !(await playOutsideLink(url))) {
      toast('Paste a soundcloud.com link to a track, playlist or artist', 'error');
      return;
    }
    link = '';
  }

  const label = (u: string) =>
    u
      .replace(/^https?:\/\/(www\.|m\.)?soundcloud\.com\//, '')
      .split('?')[0]
      .replace(/[-_]/g, ' ')
      .replace(/\//g, ' / ');
</script>

{#if ytdlp.ready}
  <OnlineSearch site="soundcloud" />
{:else}
  <div class="page">
    <YtdlpSetup />
    <header class="page-head">
      <div>
        <h1>SoundCloud</h1>
        <p class="muted">
          Paste a SoundCloud link to a track, playlist or artist. It plays in SoundCloud's own
          player, with credit to the artist.
        </p>
      </div>
    </header>

    <form class="row" onsubmit={play}>
      <label class="searchbox grow">
        <Icon name="link" size={16} />
        <input placeholder="https://soundcloud.com/artist/track" bind:value={link} />
      </label>
      <button class="btn primary" type="submit" disabled={!link.trim()}>Play</button>
    </form>
    <p class="muted small">
      SoundCloud's rules don't let apps mix its tracks into a queue with other services, so
      SoundCloud plays on its own here and doesn't join your Melody queue.
    </p>

    {#if soundcloudLinks.list.length}
      <h2>Recently played</h2>
      <ul class="links">
        {#each soundcloudLinks.list as u (u)}
          <li class:on={soundcloud.url === u}>
            <button class="open" onclick={() => playOutsideLink(u)}>
              <Icon name="play" size={14} />
              <span>{label(u)}</span>
            </button>
            <button class="icon" aria-label="Forget" onclick={() => forgetSoundCloud(u)}>
              <Icon name="close" size={14} />
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  </div>
{/if}

<style>
  .row {
    display: flex;
    gap: 8px;
    max-width: 640px;
  }
  .grow {
    flex: 1;
  }
  .small {
    font-size: 0.85em;
    max-width: 640px;
  }
  .links {
    list-style: none;
    padding: 0;
    max-width: 640px;
  }
  .links li {
    display: flex;
    align-items: center;
    border-radius: 8px;
  }
  .links li:hover,
  .links li.on {
    background: var(--hover);
  }
  .open {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    text-align: left;
    text-transform: capitalize;
  }
  .icon {
    padding: 8px;
    color: var(--muted);
  }
</style>
