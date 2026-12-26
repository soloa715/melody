<script lang="ts">
  // Context menu, text prompt and toasts.
  import { fade, fly, scale } from 'svelte/transition';
  import { flip } from 'svelte/animate';
  import { asker, chooser, dismiss, menu, nav, toasts, type MenuItem } from '../state.svelte';
  import { ms, ui } from '../ui.svelte';
  import Cover from './Cover.svelte';
  import Icon from './Icon.svelte';
  import Sheet from './Sheet.svelte';

  let sub = $state<MenuItem[] | null>(null);
  $effect(() => {
    if (menu.open) sub = null;
  });
  let subY = $state(0);
  let menuEl: HTMLDivElement | undefined = $state();
  let pos = $state({ x: 0, y: 0 });

  $effect(() => {
    if (!menu.open || !menuEl) return;
    const r = menuEl.getBoundingClientRect();
    pos = {
      x: Math.min(menu.x, innerWidth - r.width - 8),
      y: Math.min(menu.y, innerHeight - r.height - 8),
    };
  });

  function run(it: MenuItem) {
    if (it.submenu) return;
    menu.close();
    it.action?.();
  }

  function openSub(e: MouseEvent, it: MenuItem) {
    sub = it.submenu ?? null;
    subY = (e.currentTarget as HTMLElement).offsetTop;
  }
</script>

<svelte:window
  onclick={() => menu.close()}
  onkeydown={(e) =>
    e.key === 'Escape' &&
    (menu.close(), asker.open && asker.finish(false), chooser.open && chooser.finish(-1))}
  onblur={() => menu.close()}
  onresize={() => menu.close()}
/>

{#if menu.open && ui.compact}
  <Sheet label="Actions" onclose={() => menu.close()}>
    {#if menu.track && !sub}
      <div class="about">
        <Cover art={menu.track.art} seed={menu.track.album || menu.track.title} size="52px" />
        <span>
          <b dir="auto">{menu.track.title}</b>
          <span class="muted" dir="auto">{menu.track.artist}</span>
        </span>
      </div>
    {/if}
    {#if sub}
      <button class="act back" onclick={() => (sub = null)}
        ><Icon name="back" size={18} /> Back</button
      >
    {/if}
    {#key sub}
      <div class="acts" role="menu" in:fade={{ duration: ms(160) }}>
        {#each sub ?? menu.items as it}
          {#if it.separator}
            <hr />
          {:else}
            <button
              class="act"
              role="menuitem"
              class:danger={it.danger}
              onclick={() => (it.submenu ? (sub = it.submenu) : run(it))}
            >
              <span dir="auto">{it.label}</span>
              {#if it.submenu}<span class="arrow">›</span>{/if}
            </button>
          {/if}
        {/each}
      </div>
    {/key}
  </Sheet>
{:else if menu.open}
  <div
    class="menu"
    bind:this={menuEl}
    style:left="{pos.x}px"
    style:top="{pos.y}px"
    role="menu"
    tabindex="-1"
    in:scale={{ start: 0.94, duration: ms(130) }}
    onclick={(e) => e.stopPropagation()}
    onkeydown={() => {}}
  >
    {#each menu.items as it}
      {#if it.separator}
        <hr />
      {:else}
        <button
          role="menuitem"
          class:danger={it.danger}
          class:has-sub={it.submenu}
          onmouseenter={(e) => (it.submenu ? openSub(e, it) : (sub = null))}
          onclick={(e) => (it.submenu ? openSub(e, it) : run(it))}
        >
          {it.label}
          {#if it.submenu}<span class="arrow">›</span>{/if}
        </button>
      {/if}
    {/each}
    {#if sub}
      <div class="menu submenu" style:top="{subY}px">
        {#each sub as s}
          <button role="menuitem" onclick={() => run(s)}>{s.label}</button>
        {/each}
      </div>
    {/if}
  </div>
{/if}

{#if asker.open}
  <div
    class="scrim"
    role="presentation"
    transition:fade={{ duration: ms(160) }}
    onclick={() => asker.finish(false)}
  >
    <div
      class="dialog-wrap"
      role="dialog"
      aria-label={asker.title}
      tabindex="-1"
      in:scale={{ start: 0.92, duration: ms(200) }}
      onclick={(e) => e.stopPropagation()}
      onkeydown={() => {}}
    >
      <form class="dialog" onsubmit={(e) => (e.preventDefault(), asker.finish(true))}>
        <h3>{asker.title}</h3>
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={asker.value} placeholder={asker.placeholder} autofocus />
        <div class="row">
          <button type="button" class="btn" onclick={() => asker.finish(false)}>Cancel</button>
          <button type="submit" class="btn primary">OK</button>
        </div>
      </form>
    </div>
  </div>
{/if}

{#if chooser.open}
  <div
    class="scrim"
    role="presentation"
    transition:fade={{ duration: ms(160) }}
    onclick={() => chooser.finish(-1)}
  >
    <div
      class="dialog-wrap"
      role="alertdialog"
      aria-label={chooser.title}
      tabindex="-1"
      in:scale={{ start: 0.92, duration: ms(200) }}
      onclick={(e) => e.stopPropagation()}
      onkeydown={() => {}}
    >
      <div class="dialog">
        <h3>{chooser.title}</h3>
        <p dir="auto">{chooser.text}</p>
        <div class="row">
          {#each chooser.answers as _, n}
            {@const i = chooser.answers.length - 1 - n}
            <!-- svelte-ignore a11y_autofocus -->
            <button
              class="btn"
              class:primary={i === 0}
              autofocus={i === 0}
              onclick={() => chooser.finish(i)}>{chooser.answers[i]}</button
            >
          {/each}
        </div>
      </div>
    </div>
  </div>
{/if}

<div class="toasts" class:high={ui.compact && nav.nowPlaying} aria-live="polite">
  {#each toasts as t (t.id)}
    <div
      class="toast"
      class:error={t.kind === 'error'}
      role={t.kind === 'error' ? 'alert' : undefined}
      in:fly={{ y: 24, duration: ms(260) }}
      out:fade={{ duration: ms(180) }}
      animate:flip={{ duration: ms(200) }}
    >
      {t.text}
      {#if t.undo}
        <button
          class="undo"
          onclick={() => {
            dismiss(t.id);
            t.undo?.();
          }}>Undo</button
        >
      {/if}
    </div>
  {/each}
</div>

<style>
  .undo {
    margin-left: 12px;
    font-weight: 700;
    color: var(--accent-text);
    pointer-events: auto;
  }
  .menu {
    position: fixed;
    z-index: 100;
    min-width: 200px;
    max-width: 280px;
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 4px;
    border: 1px solid var(--border);
  }
  .menu button {
    display: flex;
    justify-content: space-between;
    width: 100%;
    padding: 8px 12px;
    border-radius: 4px;
    text-align: left;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .menu button:hover {
    background: var(--hover);
  }
  .danger {
    color: var(--danger);
  }
  hr {
    border: none;
    border-top: 1px solid var(--border);
    margin: 4px 0;
  }
  .submenu {
    position: absolute;
    left: calc(100% - 4px);
    max-height: 60vh;
    overflow-y: auto;
  }
  .arrow {
    color: var(--muted);
  }
  .scrim {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.5);
    z-index: 110;
    display: grid;
    place-items: center;
  }
  .dialog {
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 20px;
    width: min(380px, 90vw);
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .dialog h3 {
    margin: 0;
  }
  .dialog p {
    margin: 0;
    color: var(--muted);
    overflow-wrap: anywhere;
  }
  .dialog input {
    background: var(--bg);
    border: 1px solid var(--border);
    color: var(--fg);
    border-radius: 6px;
    padding: 10px;
    font: inherit;
  }
  .row {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .toasts {
    position: fixed;
    bottom: 110px;
    left: 50%;
    transform: translateX(-50%);
    display: flex;
    flex-direction: column;
    gap: 8px;
    z-index: 120;
    pointer-events: none;
  }
  .toast {
    background: var(--fg);
    color: var(--bg);
    padding: 8px 16px;
    border-radius: 8px;
    font-weight: 500;
    border: 1px solid var(--border);
    text-align: center;
  }
  .about {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 4px 20px 14px;
    border-bottom: 1px solid var(--border);
    margin-bottom: 6px;
  }
  .about > span {
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .about > span > * {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .act {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    padding: 13px 22px;
    font-size: 16px;
    text-align: left;
  }
  .act:active {
    background: var(--hover);
  }
  .back {
    justify-content: flex-start;
    gap: 8px;
    color: var(--muted);
  }
  .acts hr {
    margin: 6px 22px;
  }
  @media (max-width: 700px) {
    .toasts {
      width: calc(100vw - 32px);
      bottom: 156px;
      align-items: center;
    }
    /* Clear of the big player's buttons. */
    .toasts.high {
      bottom: auto;
      top: calc(64px + env(safe-area-inset-top));
    }
  }
  .toast.error {
    background: var(--danger);
    color: white;
  }
</style>
