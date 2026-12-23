<script lang="ts">
  import { updates } from '../updates.svelte';
  import Icon from './Icon.svelte';
</script>

{#if updates.banner && updates.info}
  <div class="banner" role="status">
    <span class="dot" aria-hidden="true"></span>
    <span class="text">
      <b>Melody {updates.info.latest}</b> is ready to install.
      <span class="muted">You have {updates.info.current}.</span>
    </span>
    <button class="btn primary" onclick={() => updates.install()} disabled={updates.installing}>
      {updates.installing
        ? 'Installing…'
        : updates.info.can_install
          ? 'Install and restart'
          : 'Download'}
    </button>
    <button class="icon" aria-label="Not now" onclick={() => updates.dismiss()}>
      <Icon name="close" size={16} />
    </button>
  </div>
{/if}

<style>
  .banner {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px 10px 16px;
    margin: 0 0 16px;
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--warn);
    flex: none;
  }
  .text {
    flex: 1;
    min-width: 0;
  }
  @media (max-width: 700px) {
    .banner {
      flex-wrap: wrap;
      margin: 0;
      padding: 12px 14px;
      border-radius: 16px;
    }
    .text {
      flex-basis: 60%;
    }
    .btn {
      order: 3;
      flex: 1 0 100%;
      justify-content: center;
    }
  }
</style>
