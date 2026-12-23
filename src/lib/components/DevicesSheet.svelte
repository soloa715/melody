<script lang="ts">
  // Quick handoff: move what's playing to another device, or bring it here.
  import { devices } from '../sync.svelte';
  import { player } from '../player.svelte';
  import { nav } from '../state.svelte';
  import type { SyncNow } from '../api';
  import { ago } from '../format';
  import { ui } from '../ui.svelte';
  import Icon from './Icon.svelte';
  import Seek from './Seek.svelte';
  import Sheet from './Sheet.svelte';

  $effect(() => devices.watch());

  const lan = $derived(devices.status?.lan);
  const peers = $derived(lan?.peers ?? []);
  // Devices only reachable through Google Drive, with a recent song.
  const away = $derived(
    (devices.status?.drive.devices ?? []).filter(
      (d) =>
        !peers.some((p) => p.id === d.id && p.online) &&
        d.now?.queue.length &&
        Date.now() / 1000 - d.at < 3 * 24 * 3600,
    ),
  );

  const song = (n: SyncNow | null) => (n?.queue.length ? n.queue[n.index] : null);

  function close() {
    nav.devicesOpen = false;
  }
</script>

{#snippet body()}
  <header>
    <h2>Your devices</h2>
    <button class="icon" aria-label="Close" onclick={close}><Icon name="close" size={18} /></button>
  </header>

  <div class="here">
    <Icon name="devices" size={18} />
    <div class="grow">
      <b>This device</b>
      <span class="muted">{lan?.name ?? ''}</span>
    </div>
  </div>

  {#each peers as p (p.id)}
    {@const t = song(p.now)}
    <div class="dev" class:off={!p.online}>
      <div class="top">
        <div class="grow">
          <b>{p.name}</b>
          <span class="muted">
            {#if !p.online}Not on this Wi-Fi right now
            {:else if t}{p.now?.playing ? 'Playing' : 'Paused'}: {t.title} · {t.artist}
            {:else}Nothing playing{/if}
          </span>
        </div>
        {#if p.online && t}
          <div class="ctl">
            <button
              class="icon"
              aria-label="Previous"
              onclick={() => devices.send(p, { c: 'prev' })}
            >
              <Icon name="prev" size={16} />
            </button>
            <button
              class="icon"
              aria-label="Play or pause"
              onclick={() => devices.send(p, { c: 'toggle' }, { playing: !p.now?.playing })}
            >
              <Icon name={p.now?.playing ? 'pause' : 'play'} size={16} />
            </button>
            <button class="icon" aria-label="Next" onclick={() => devices.send(p, { c: 'next' })}>
              <Icon name="next" size={16} />
            </button>
          </div>
        {/if}
      </div>
      {#if p.online && t && p.now?.volume != null}
        <div class="vol">
          <Icon name={p.now.muted ? 'mute' : 'volume'} size={16} />
          <Seek
            label="Volume on {p.name}"
            live
            step={0.01}
            value={p.now.muted ? 0 : p.now.volume}
            max={1}
            onchange={(v) => devices.send(p, { c: 'volume', v }, { volume: v, muted: false })}
          />
        </div>
      {/if}
      {#if p.online && p.error && !t}
        <p class="muted err">
          Melody sees {p.name} but can't connect to it. Update Melody on both devices, and allow it in
          the computer's firewall if it asks.
        </p>
      {/if}
      {#if p.online}
        <div class="row">
          {#if devices.target?.id === p.id}
            <button class="btn" onclick={() => devices.use(null)}>Stop controlling</button>
          {:else}
            {#if t && !player.playing}
              <button class="btn" onclick={() => devices.use(p.id)}>Control</button>
            {/if}
            <button
              class="btn"
              disabled={!player.current}
              onclick={() => devices.sendTo(p.id, p.name)}
            >
              Play there
            </button>
          {/if}
          <button class="btn" disabled={!t} onclick={() => devices.takeFrom(p.id, p.name)}>
            Play here
          </button>
        </div>
      {/if}
    </div>
  {/each}

  {#each away as d (d.id)}
    {@const t = song(d.now)}
    <div class="dev">
      <div class="top">
        <div class="grow">
          <b>{d.name}</b>
          <span class="muted">Last played {t?.title} · {t?.artist}, {ago(d.at)}</span>
        </div>
      </div>
      <div class="row">
        <button class="btn" onclick={() => d.now && devices.resume(d.now)}>Continue here</button>
      </div>
    </div>
  {/each}

  {#if !peers.length && !away.length}
    <p class="muted">
      No other devices yet. Open Melody on your phone or computer, then pair them in Settings → Your
      devices.
    </p>
  {/if}
  <button
    class="btn"
    onclick={() => {
      close();
      nav.go({ name: 'settings' });
      setTimeout(() => document.getElementById('devices')?.scrollIntoView(), 50);
    }}
  >
    Device settings
  </button>
{/snippet}

{#if ui.compact}
  <Sheet label="Your devices" onclose={close}><div class="inner">{@render body()}</div></Sheet>
{:else}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="scrim" onclick={close}></div>
  <div class="sheet" role="dialog" aria-label="Your devices">
    {@render body()}
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.45);
    z-index: 60;
  }
  .sheet {
    position: fixed;
    z-index: 61;
    right: 16px;
    bottom: 96px;
    width: min(380px, calc(100vw - 32px));
    max-height: min(560px, calc(100dvh - 140px));
    overflow-y: auto;
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 14px 16px 16px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .inner {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding: 0 20px 8px;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  h2 {
    margin: 0;
    font-size: 1.05em;
  }
  .here,
  .top {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .grow {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .grow span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.85em;
  }
  .dev {
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 10px 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .dev.off {
    opacity: 0.6;
  }
  .ctl {
    display: flex;
    gap: 2px;
  }
  .vol {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .err {
    margin: 0;
    font-size: 0.85em;
  }
  .row {
    display: flex;
    gap: 8px;
  }
  .row .btn {
    flex: 1;
  }
</style>
