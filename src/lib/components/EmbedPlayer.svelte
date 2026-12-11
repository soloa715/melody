<script lang="ts">
  import { embed, videoId } from '../outside.svelte';
  import Icon from './Icon.svelte';

  let link = $derived(
    embed.kind === 'yt' && embed.current
      ? `https://www.youtube.com/watch?v=${videoId(embed.current)}`
      : embed.url,
  );
</script>

{#if embed.kind}
  <div class="embed" class:big={embed.big} class:sc={embed.kind === 'sc'}>
    <div class="head">
      <span class="badge">{embed.kind === 'yt' ? 'YouTube' : 'SoundCloud'}</span>
      <span class="title" title={embed.current?.title ?? embed.url}>
        {#if embed.current}
          {embed.current.title}{embed.current.artist ? ` · ${embed.current.artist}` : ''}
        {:else}
          {embed.url.replace(/^https?:\/\/(www\.)?/, '')}
        {/if}
      </span>
      {#if embed.kind === 'yt' && embed.list.length > 1}
        <button
          class="icon"
          aria-label="Previous video"
          disabled={embed.index === 0}
          onclick={() => embed.prev()}><Icon name="prev" size={14} /></button
        >
        <button
          class="icon"
          aria-label="Next video"
          disabled={embed.index >= embed.list.length - 1}
          onclick={() => embed.next()}><Icon name="next" size={14} /></button
        >
      {/if}
      <a class="icon" href={link} target="_blank" rel="noreferrer" title="Open on the website">
        <Icon name="link" size={14} />
      </a>
      {#if embed.kind === 'yt'}
        <button
          class="icon"
          aria-label={embed.big ? 'Smaller' : 'Bigger'}
          title={embed.big ? 'Smaller' : 'Bigger'}
          onclick={() => (embed.big = !embed.big)}><Icon name="mini" size={14} /></button
        >
      {/if}
      <button class="icon" aria-label="Close player" onclick={() => embed.close()}>
        <Icon name="close" size={14} />
      </button>
    </div>
    <iframe
      bind:this={embed.frame}
      src={embed.src}
      title="{embed.kind === 'yt' ? 'YouTube' : 'SoundCloud'} player"
      allow="autoplay; encrypted-media; picture-in-picture; fullscreen"
      referrerpolicy="strict-origin-when-cross-origin"
    ></iframe>
    {#if embed.error}
      <div class="err">
        <span>{embed.error}</span>
        {#if embed.kind === 'yt' && embed.current}
          <a
            class="btn small"
            href="https://music.youtube.com/watch?v={videoId(embed.current)}"
            target="_blank"
            rel="noreferrer">Open in YouTube Music</a
          >
        {/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  .embed {
    position: fixed;
    right: 16px;
    bottom: 96px;
    width: 360px;
    z-index: 40;
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 12px;
    overflow: hidden;
    box-shadow: 0 12px 40px rgb(0 0 0 / 0.45);
  }
  .embed.big {
    width: min(720px, calc(100vw - 32px));
  }
  .head {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 8px;
    font-size: 0.85em;
  }
  .badge {
    background: var(--accent);
    color: #000;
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
  .icon:disabled {
    opacity: 0.35;
  }
  iframe {
    display: block;
    width: 100%;
    aspect-ratio: 16 / 9;
    border: 0;
    background: #000;
  }
  .sc iframe {
    aspect-ratio: auto;
    height: 300px;
  }
  .err {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    padding: 6px 10px;
    font-size: 0.85em;
    color: var(--danger);
  }
</style>
