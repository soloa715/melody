<script lang="ts">
  // One part of the settings on computers: only the groups that belong to it, side by side.
  import { setContext, type Snippet } from 'svelte';

  let { id, children }: { id: string; children: Snippet } = $props();
  // svelte-ignore state_referenced_locally
  setContext('settings-part', id);
</script>

<div class="groups">{@render children()}</div>

<style>
  .groups {
    columns: 2 430px;
    column-gap: 18px;
  }
  .groups:has(> :global(section:only-child)) {
    columns: auto;
  }
</style>
