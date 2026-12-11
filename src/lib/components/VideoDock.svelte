<script lang="ts">
  // YouTube's official player. It must stay visible while it plays, so it sits in the
  // corner, or over the cover spot in Now Playing while that screen is open. The iframe is
  // never moved in the page (that would reload it); only its box changes.
  import { nav } from '../state.svelte';
  import { player } from '../player.svelte';
  import { video, videoId } from '../outside.svelte';
  import Icon from './Icon.svelte';

  let rect = $state<{ x: number; y: number; w: number; h: number } | null>(null);

  $effect(() => {
    const slot = video.slot;
    if (!slot || !nav.nowPlaying) {
      rect = null;
      return;
    }
    let raf = 0;
    const follow = () => {
      const r = slot.getBoundingClientRect();
      if (!rect || r.x !== rect.x || r.y !== rect.y || r.width !== rect.w || r.height !== rect.h)
        rect = { x: r.x, y: r.y, w: r.width, h: r.height };
      raf = requestAnimationFrame(follow);
    };
    follow();
    return () => cancelAnimationFrame(raf);
  });

  let link = $derived(
    video.track ? `https://music.youtube.com/watch?v=${videoId(video.track)}` : '',
  );
</script>

{#if video.src}
  <div
    class="dock"
    class:large={video.large}
    class:docked={!!rect}
    style:left={rect ? `${rect.x}px` : null}
    style:top={rect ? `${rect.y}px` : null}
    style:width={rect ? `${rect.w}px` : null}
    style:height={rect ? `${rect.h}px` : null}
  >
    <iframe
      bind:this={video.frame}
      src={video.src}
      title="YouTube player"
      allow="autoplay; encrypted-media; picture-in-picture; fullscreen"
      referrerpolicy="strict-origin-when-cross-origin"
    ></iframe>
    {#if !rect}
      <div class="tools">
        <button
          class="icon"
          title="Open Now Playing"
          aria-label="Open Now Playing"
          onclick={() => (nav.nowPlaying = true)}><Icon name="lyrics" size={14} /></button
        >
        <button
          class="icon"
          title={video.large ? 'Smaller' : 'Bigger'}
          aria-label={video.large ? 'Smaller' : 'Bigger'}
          onclick={() => video.toggleSize()}><Icon name="mini" size={14} /></button
        >
      </div>
    {/if}
    {#if video.error}
      <div class="err">
        <span>{video.error}</span>
        {#if link}
          <a href={link} target="_blank" rel="noreferrer" onclick={() => player.pause()}
            >Open in YouTube Music</a
          >
        {/if}
      </div>
    {/if}
  </div>
{/if}

<style>
  .dock {
    position: fixed;
    right: 16px;
    bottom: 96px;
    width: 356px;
    height: 200px;
    z-index: 30;
    border-radius: 12px;
    overflow: hidden;
    background: #000;
    box-shadow: 0 12px 40px rgb(0 0 0 / 0.5);
    transition:
      width 0.2s,
      height 0.2s;
  }
  .dock.large {
    width: 480px;
    height: 270px;
  }
  .dock.docked {
    right: auto;
    bottom: auto;
    border-radius: 12px;
    box-shadow: 0 20px 60px rgb(0 0 0 / 0.5);
    transition: none;
  }
  iframe {
    width: 100%;
    height: 100%;
    border: 0;
    display: block;
  }
  .tools {
    position: absolute;
    top: 6px;
    right: 6px;
    display: flex;
    gap: 4px;
    opacity: 0;
    transition: opacity 0.15s;
  }
  .dock:hover .tools {
    opacity: 1;
  }
  .icon {
    width: 26px;
    height: 26px;
    display: grid;
    place-items: center;
    border-radius: 6px;
    background: rgb(0 0 0 / 0.65);
    color: #fff;
  }
  .err {
    position: absolute;
    inset: auto 0 0 0;
    padding: 8px 10px;
    background: rgb(0 0 0 / 0.8);
    color: #fff;
    font-size: 0.85em;
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
    align-items: center;
  }
  .err a {
    color: var(--accent);
    text-decoration: underline;
  }
</style>
