<script lang="ts">
  // Context menu, text prompt and toasts.
  import { asker, menu, toasts, type MenuItem } from '../state.svelte';

  let sub = $state<MenuItem[] | null>(null);
  let subY = $state(0);
  let menuEl: HTMLDivElement | undefined = $state();
  let pos = $state({ x: 0, y: 0 });

  $effect(() => {
    if (!menu.open || !menuEl) return;
    sub = null;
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
  onkeydown={(e) => e.key === 'Escape' && (menu.close(), asker.open && asker.finish(false))}
  onblur={() => menu.close()}
  onresize={() => menu.close()}
/>

{#if menu.open}
  <div
    class="menu"
    bind:this={menuEl}
    style:left="{pos.x}px"
    style:top="{pos.y}px"
    role="menu"
    tabindex="-1"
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
  <div class="scrim" role="presentation" onclick={() => asker.finish(false)}>
    <div
      class="dialog-wrap"
      role="dialog"
      aria-label={asker.title}
      tabindex="-1"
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

<div class="toasts" aria-live="polite">
  {#each toasts as t (t.id)}
    <div class="toast" class:error={t.kind === 'error'}>{t.text}</div>
  {/each}
</div>

<style>
  .menu {
    position: fixed;
    z-index: 100;
    min-width: 200px;
    max-width: 280px;
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 4px;
    box-shadow: 0 12px 40px rgb(0 0 0 / 0.45);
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
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.3);
    animation: pop 0.2s ease-out;
  }
  .toast.error {
    background: var(--danger);
    color: white;
  }
  @keyframes pop {
    from {
      transform: translateY(10px);
      opacity: 0;
    }
  }
</style>
