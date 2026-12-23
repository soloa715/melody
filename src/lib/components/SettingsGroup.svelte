<script lang="ts">
  // One group of settings. Phones show a list of groups that open one at a time.
  import type { Snippet } from 'svelte';
  import { slide } from 'svelte/transition';
  import { ms, ui } from '../ui.svelte';
  import Icon from './Icon.svelte';

  let {
    title,
    icon,
    hint,
    id,
    children,
  }: { title: string; icon: string; hint: string; id?: string; children: Snippet } = $props();
  let open = $state(false);
</script>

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
    {@render children()}
  {/if}
</section>

<style>
  section {
    max-width: 720px;
    margin-bottom: 32px;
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
  .body {
    padding: 0 14px 16px;
  }
</style>
