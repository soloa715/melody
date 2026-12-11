<script lang="ts">
  import { soundcloud } from '../outside.svelte';
  import Icon from './Icon.svelte';
</script>

{#if soundcloud.src}
  <div class="tile">
    <div class="head">
      <span class="badge">SoundCloud</span>
      <span class="title"
        >{soundcloud.url.replace(/^https?:\/\/(www\.)?soundcloud\.com\//, '')}</span
      >
      <a
        class="icon"
        href={soundcloud.url}
        target="_blank"
        rel="noreferrer"
        title="Open on SoundCloud"
      >
        <Icon name="link" size={14} />
      </a>
      <button class="icon" aria-label="Close SoundCloud" onclick={() => soundcloud.close()}>
        <Icon name="close" size={14} />
      </button>
    </div>
    <iframe
      bind:this={soundcloud.frame}
      src={soundcloud.src}
      title="SoundCloud player"
      allow="autoplay"
    ></iframe>
    {#if soundcloud.error}<div class="err">{soundcloud.error}</div>{/if}
  </div>
{/if}

<style>
  .tile {
    position: fixed;
    right: 16px;
    bottom: 96px;
    width: 360px;
    z-index: 30;
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 12px;
    overflow: hidden;
    box-shadow: 0 12px 40px rgb(0 0 0 / 0.45);
  }
  .head {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 8px;
    font-size: 0.85em;
  }
  .badge {
    background: #ff5500;
    color: #fff;
    font-weight: 700;
    font-size: 0.75em;
    padding: 2px 6px;
    border-radius: 4px;
  }
  .title {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .icon {
    display: grid;
    place-items: center;
    width: 24px;
    height: 24px;
    border-radius: 6px;
    color: var(--muted);
  }
  .icon:hover {
    background: var(--hover);
    color: var(--fg);
  }
  iframe {
    display: block;
    width: 100%;
    height: 300px;
    border: 0;
  }
  .err {
    padding: 6px 10px;
    font-size: 0.85em;
    color: var(--danger);
  }
</style>
