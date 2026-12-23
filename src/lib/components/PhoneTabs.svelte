<script lang="ts">
  import { nav, type Route } from '../state.svelte';
  import { haptic } from '../ui.svelte';
  import Icon from './Icon.svelte';

  const TABS: { route: Route; label: string; icon: string }[] = [
    { route: { name: 'home' }, label: 'Home', icon: 'home' },
    { route: { name: 'search', query: '' }, label: 'Search', icon: 'search' },
    { route: { name: 'library' }, label: 'Library', icon: 'playlist' },
    { route: { name: 'settings' }, label: 'Settings', icon: 'settings' },
  ];

  // Pages opened from a tab keep that tab lit: an album found in Search is under Search.
  let active = $derived.by(() => {
    for (const r of [nav.route, ...[...nav.history].reverse()]) {
      const i = TABS.findIndex((t) => t.route.name === r.name);
      if (i >= 0) return i;
    }
    return 0;
  });

  function open(r: Route) {
    haptic(5);
    nav.tab(r);
  }
</script>

<nav class="tabs" aria-label="Main">
  <i class="pill" style:transform="translateX({active * 100}%)"><b></b></i>
  {#each TABS as t, i}
    <button
      class:active={i === active}
      aria-current={i === active ? 'page' : undefined}
      onclick={() => open(t.route)}
    >
      <span class="ic"><Icon name={t.icon} size={21} /></span>
      <span>{t.label}</span>
    </button>
  {/each}
</nav>

<style>
  .tabs {
    position: relative;
    display: flex;
    padding: 6px 0 calc(6px + env(safe-area-inset-bottom));
  }
  button {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 3px;
    padding: 5px 0;
    font-size: 11.5px;
    font-weight: 500;
    color: var(--muted);
    transition: color 0.2s;
    position: relative;
  }
  .ic {
    display: grid;
    transition: transform 0.35s cubic-bezier(0.34, 1.56, 0.64, 1);
  }
  .active {
    color: var(--accent-text);
    font-weight: 600;
  }
  .active .ic {
    transform: translateY(-1px) scale(1.08);
  }
  .pill {
    position: absolute;
    left: 0;
    top: 7px;
    width: 25%;
    display: grid;
    place-items: center;
    transition: transform 0.4s cubic-bezier(0.3, 1.2, 0.4, 1);
  }
  .pill b {
    width: 56px;
    height: 29px;
    border-radius: 15px;
    background: color-mix(in srgb, var(--accent) 17%, transparent);
  }
</style>
