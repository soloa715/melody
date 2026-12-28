<script lang="ts">
  import { downloads } from '../downloads.svelte';
  import { formatSize } from '../format';
  import Collection from './Collection.svelte';
</script>

<Collection
  kind="On this device"
  title="Downloads"
  subtitle={downloads.bytes ? formatSize(downloads.bytes) : ''}
  seed="↓"
  tracks={downloads.tracks}
  allDownloads
  empty="Press the download button on a song or a playlist to play it without internet."
/>
