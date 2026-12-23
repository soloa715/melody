<script lang="ts">
  import { api, isPhone, pickFolder } from '../api';
  import { library, nav, toast } from '../state.svelte';
  import Icon from '../components/Icon.svelte';

  async function add() {
    if (isPhone) {
      if (await api.phoneMusicAccess().catch(() => false)) {
        await library.refresh();
        library.rescan();
      } else toast('Melody needs permission to read the music on this phone');
      return;
    }
    const p = await pickFolder();
    if (p) await library.addFolder(p);
  }
</script>

<div class="empty">
  {#if library.scan && !library.scan.done}
    <h2>Scanning your music…</h2>
    <p>{library.scan.scanned.toLocaleString()} of {library.scan.total.toLocaleString()} files</p>
  {:else}
    <Icon name="music" size={48} />
    <h2>Your library is empty</h2>
    <p>
      {isPhone
        ? 'Search for any song to play it, or add the music on this phone.'
        : 'Add a folder with music and Melody will find every song in it.'}
    </p>
    <div class="row">
      <button class="btn primary" onclick={add}
        ><Icon name="folder" size={16} />
        {isPhone ? 'Find music on this phone' : 'Add music folder'}</button
      >
      <button class="btn" onclick={() => nav.go({ name: 'search', query: '' })}>Search</button>
    </div>
  {/if}
</div>

<style>
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    text-align: center;
    padding: 60px 20px;
    color: var(--muted);
    gap: 4px;
  }
  h2 {
    color: var(--fg);
    margin: 12px 0 0;
  }
  .row {
    display: flex;
    gap: 8px;
    margin-top: 16px;
  }
</style>
