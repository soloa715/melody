<script lang="ts">
  import { imports, playLink } from '../imports.svelte';
  import Icon from '../components/Icon.svelte';

  let name = $state('');
  let text = $state('');
  let link = $state('');
  let spotify = $state('');

  function submitSpotify(e: SubmitEvent) {
    e.preventDefault();
    if (spotify.trim()) imports.spotify(spotify.trim()).then(() => (spotify = ''));
  }

  function submitText(e: SubmitEvent) {
    e.preventDefault();
    if (text.trim()) imports.text(name, text);
  }

  function submitLink(e: SubmitEvent) {
    e.preventDefault();
    if (link.trim()) playLink(link.trim());
  }
</script>

<div class="page">
  <header class="page-head">
    <div>
      <h1>Import & links</h1>
      <p class="muted">
        Bring playlists from other apps. Melody finds each song in your library and on your
        connected servers.
      </p>
    </div>
  </header>

  {#if imports.busy}
    <div class="progress" role="status">
      Matching songs…
      {#if imports.progress}{imports.progress.done} / {imports.progress.total}{/if}
    </div>
  {/if}

  <section>
    <h2>Import from Spotify</h2>
    <p class="muted">
      Paste the link of a public Spotify playlist or album (Share → Copy link). Each song plays from
      the best match Melody finds for it. A playlist keeps following Spotify: songs added, removed
      or moved there change in Melody too. Without a Spotify sign-in, Spotify only shares the first
      100 songs; sign in on the Spotify page to bring in the whole list.
    </p>
    <form class="row" onsubmit={submitSpotify}>
      <input
        placeholder="https://open.spotify.com/playlist/…"
        bind:value={spotify}
        aria-label="Spotify link"
      />
      <button class="btn primary" type="submit" disabled={imports.busy || !spotify.trim()}>
        <Icon name="import" size={16} /> Import
      </button>
    </form>
  </section>

  <section>
    <h2>Import a playlist file</h2>
    <p class="muted">
      M3U, M3U8, PLS, XSPF, iTunes/Apple Music XML or text exports, and CSV files from Exportify
      (Spotify), TuneMyMusic or Soundiiz (YouTube Music, Deezer, Tidal, Amazon…).
    </p>
    <button class="btn primary" disabled={imports.busy} onclick={() => imports.file()}>
      <Icon name="import" size={16} /> Choose a file…
    </button>
    <details>
      <summary>How do I export my playlists?</summary>
      <ul>
        <li>
          <b>Spotify:</b> open
          <a href="https://exportify.net" target="_blank" rel="noreferrer">exportify.net</a>, sign
          in and export a playlist as CSV.
        </li>
        <li>
          <b>Apple Music / iTunes:</b> select a playlist, then File → Library → Export Playlist… (text
          or XML both work).
        </li>
        <li>
          <b>YouTube Music, Deezer, Tidal, Amazon Music:</b> use TuneMyMusic or Soundiiz to export the
          playlist to a CSV file.
        </li>
        <li><b>Other players (foobar2000, VLC, Winamp, MusicBee):</b> save the playlist as M3U.</li>
      </ul>
    </details>
  </section>

  <section>
    <h2>Paste a list of songs</h2>
    <form onsubmit={submitText}>
      <input placeholder="Playlist name" bind:value={name} aria-label="Playlist name" />
      <textarea
        rows="8"
        placeholder={'One song per line, like:\nDaft Punk - One More Time\nAdele - Hello'}
        bind:value={text}
        aria-label="Songs"
      ></textarea>
      <button class="btn" type="submit" disabled={imports.busy || !text.trim()}
        >Make playlist</button
      >
    </form>
  </section>

  <section>
    <h2>Play a link</h2>
    <p class="muted">
      An internet radio stream, an MP3/FLAC/Ogg file on the web, or an M3U/PLS playlist link.
    </p>
    <form class="row" onsubmit={submitLink}>
      <input placeholder="https://" bind:value={link} aria-label="Link" />
      <button class="btn" type="submit"><Icon name="play" size={14} /> Play</button>
    </form>
  </section>
</div>

<style>
  section {
    max-width: 640px;
    margin-bottom: 28px;
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  form.row {
    flex-direction: row;
  }
  input,
  textarea {
    flex: 1;
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 10px;
    font: inherit;
    color: inherit;
  }
  form .btn {
    align-self: flex-start;
  }
  details {
    margin-top: 12px;
    color: var(--muted);
  }
  details a {
    color: var(--accent);
  }
  .progress {
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 10px 14px;
    margin-bottom: 16px;
    max-width: 640px;
  }
</style>
