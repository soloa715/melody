<script lang="ts">
  // One group of settings: a card on computers. Phones show a list of groups that open one at a time.
  import { getContext, type Snippet } from 'svelte';
  import { slide } from 'svelte/transition';
  import { settingsPage } from '../settingsPage.svelte';
  import { nav } from '../state.svelte';
  import { ms, ui } from '../ui.svelte';
  import Icon from './Icon.svelte';

  let {
    title,
    icon,
    hint,
    page,
    words = '',
    id,
    children,
  }: {
    title: string;
    icon: string;
    hint: string;
    /** The settings page it's on. */
    page: string;
    /** More words that find it in the settings search. */
    words?: string;
    id?: string;
    children: Snippet;
  } = $props();
  // Opened from a link to its page, such as the one under a song without lyrics.
  // svelte-ignore state_referenced_locally
  let open = $state(nav.route.name === 'settings' && nav.route.page === page);

  const part = getContext<string | undefined>('settings-part');
  let shown = $derived.by(() => {
    const find = settingsPage.find.trim().toLowerCase();
    // The settings are drawn once for each part; this is another part's.
    if (part && part !== page) return false;
    if (!find) return true;
    const all = `${title} ${hint} ${words}`.toLowerCase();
    return find.split(/\s+/).every((w) => all.includes(w));
  });
</script>

{#if shown}
  <section {id} class:compact={ui.compact} class:open>
    {#if ui.compact}
      <button class="head" aria-expanded={open} onclick={() => (open = !open)}>
        <span class="ic"><Icon name={icon} size={20} /></span>
        <span class="text"><b>{title}</b><span>{hint}</span></span>
        <span class="chev"><Icon name="down" size={20} /></span>
      </button>
      {#if open}
        <div class="body" transition:slide={{ duration: ms(260) }}>{@render children()}</div>
      {/if}
    {:else}
      <h2>{title}</h2>
      <p class="muted hint">{hint}</p>
      <div class="body">{@render children()}</div>
    {/if}
  </section>
{/if}

<style>
  section {
    margin-bottom: 18px;
    break-inside: avoid;
  }
  section:not(.compact) {
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 14px;
    padding: 18px 20px;
  }
  h2 {
    margin: 0;
    font-size: 17px;
  }
  .hint {
    margin: 2px 0 10px;
    font-size: 0.88em;
  }
  /* Every setting looks the same: what it is on the left, its control on the right. */
  .body :global(.field) {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    min-height: 46px;
    padding: 8px 0;
  }
  .body :global(.field:not(:last-child)) {
    border-bottom: 1px solid var(--border);
  }
  .body :global(.field.check) {
    flex-direction: row-reverse;
  }
  .body :global(.field > select),
  .body :global(.field > input:not([type='checkbox'], [type='range'])) {
    flex: 0 1 280px;
    min-width: 0;
  }
  .body :global(.field input[type='checkbox']) {
    appearance: none;
    flex: none;
    position: relative;
    width: 40px;
    height: 24px;
    margin: 0;
    border-radius: 12px;
    background: var(--border);
    cursor: pointer;
    transition: background 0.18s;
  }
  .body :global(.field input[type='checkbox']::after) {
    content: '';
    position: absolute;
    top: 3px;
    left: 3px;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: #fff;
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.35);
    transition: transform 0.18s;
  }
  .body :global(.field input[type='checkbox']:checked) {
    background: var(--accent);
  }
  .body :global(.field input[type='checkbox']:checked::after) {
    transform: translateX(16px);
  }
  .body :global(.field input[type='checkbox']:disabled) {
    opacity: 0.5;
  }
  .compact {
    margin-bottom: 10px;
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 16px;
    overflow: hidden;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 14px;
    width: 100%;
    padding: 14px;
    text-align: left;
  }
  .ic {
    color: var(--accent-text);
    display: grid;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .text b {
    font-weight: 600;
  }
  .text span {
    color: var(--muted);
    font-size: 13px;
  }
  .chev {
    display: grid;
    color: var(--muted);
    transition: transform 0.25s;
  }
  .open .chev {
    transform: rotate(180deg);
  }
  .compact .body {
    padding: 0 14px 16px;
  }
</style>
