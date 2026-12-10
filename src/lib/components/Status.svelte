<script lang="ts">
  // Loading / error / empty states for online pages.
  let {
    loading,
    error,
    empty = false,
    emptyText = 'Nothing found.',
    retry,
  }: {
    loading: boolean;
    error: string | null;
    empty?: boolean;
    emptyText?: string;
    retry?: () => void;
  } = $props();
</script>

{#if loading}
  <div class="status"><span class="spin"></span> Loading…</div>
{:else if error}
  <div class="status err">
    <p>Couldn't load this: {error}</p>
    {#if retry}<button class="btn" onclick={retry}>Try again</button>{/if}
  </div>
{:else if empty}
  <div class="status"><p>{emptyText}</p></div>
{/if}

<style>
  .status {
    padding: 24px 4px;
    color: var(--muted);
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
  }
  .err p {
    color: var(--danger);
    margin: 0;
    flex-basis: 100%;
  }
  .spin {
    width: 16px;
    height: 16px;
    border: 2px solid var(--track);
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
