<script lang="ts">
  import { library } from '../state.svelte';
  import Collection from './Collection.svelte';

  let tracks = $derived(library.tracks.filter((t) => t.favorite));
</script>

<Collection
  kind="Collection"
  title="Favorites"
  seed="♥"
  {tracks}
  empty="Tap the heart on any song to add it here."
/>
