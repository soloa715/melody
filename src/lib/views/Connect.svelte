<script lang="ts">
  import { api } from '../api';
  import { library, nav, toast } from '../state.svelte';

  type Kind = 'subsonic' | 'jellyfin' | 'plex' | 'webdav';
  let kind = $state<Kind>('subsonic');
  const PLACEHOLDER: Record<Kind, string> = {
    subsonic: 'https://music.example.com',
    jellyfin: 'https://jellyfin.example.com',
    plex: 'http://192.168.1.10:32400',
    webdav: 'https://cloud.example.com/remote.php/dav/files/me/Music',
  };
  const NOTE: Record<Kind, string> = {
    subsonic: "Melody doesn't store your password. It keeps the login token the server gives back.",
    jellyfin: "Melody doesn't store your password. It keeps the login token the server gives back.",
    plex: 'Melody signs in through plex.tv and keeps only the token. Using two-factor sign-in? Leave the username empty and paste a Plex token as the password.',
    webdav:
      'WebDAV has no login tokens, so Melody keeps this password on this computer to stream your files. Use an app password (Nextcloud: Settings → Security → Devices & sessions).',
  };
  let url = $state('');
  let username = $state('');
  let password = $state('');
  let name = $state('');
  let busy = $state(false);
  let error = $state<string | null>(null);

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    busy = true;
    error = null;
    try {
      const s = await api.connectServer(kind, name, url, username, password);
      password = '';
      await library.refreshSources();
      toast(`Connected to ${s.name}`);
      nav.go({ name: 'server', id: s.id });
    } catch (err) {
      error = String(err);
    } finally {
      busy = false;
    }
  }
</script>

<div class="page">
  <header class="page-head">
    <div>
      <h1>Connect your music</h1>
      <p class="muted">Stream your own collection from anywhere.</p>
    </div>
  </header>

  <form class="form" onsubmit={submit}>
    <div class="kinds">
      <label class:on={kind === 'subsonic'}>
        <input type="radio" bind:group={kind} value="subsonic" />
        <b>Navidrome / Subsonic</b>
        <span
          >Navidrome, Airsonic, Gonic, Funkwhale, Ampache, Koel (with its Subsonic plugin), LMS and
          other Subsonic-compatible servers</span
        >
      </label>
      <label class:on={kind === 'jellyfin'}>
        <input type="radio" bind:group={kind} value="jellyfin" />
        <b>Jellyfin / Emby</b>
        <span>Music libraries on a Jellyfin or Emby media server</span>
      </label>
      <label class:on={kind === 'plex'}>
        <input type="radio" bind:group={kind} value="plex" />
        <b>Plex</b>
        <span>Music libraries on a Plex Media Server</span>
      </label>
      <label class:on={kind === 'webdav'}>
        <input type="radio" bind:group={kind} value="webdav" />
        <b>Shared folder (WebDAV)</b>
        <span>Nextcloud, ownCloud, Synology/QNAP/TrueNAS, rclone or any WebDAV share</span>
      </label>
    </div>
    <label class="field">
      <span>{kind === 'webdav' ? 'Folder address' : 'Server address'}</span>
      <input required placeholder={PLACEHOLDER[kind]} bind:value={url} />
    </label>
    <label class="field">
      <span>{kind === 'plex' ? 'Plex email or username (empty to use a token)' : 'Username'}</span>
      <input required={kind !== 'plex'} autocomplete="username" bind:value={username} />
    </label>
    <label class="field">
      <span>{kind === 'plex' && !username ? 'Plex token' : 'Password'}</span>
      <input type="password" autocomplete="current-password" bind:value={password} />
    </label>
    <label class="field">
      <span>Name (optional)</span>
      <input placeholder="Home server" bind:value={name} />
    </label>
    {#if error}<p class="error">{error}</p>{/if}
    <div class="row">
      <button class="btn primary" type="submit" disabled={busy}
        >{busy ? 'Connecting…' : 'Connect'}</button
      >
    </div>
    <p class="muted small">{NOTE[kind]}</p>
  </form>
</div>

<style>
  .form {
    max-width: 560px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .kinds {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 10px;
  }
  .kinds label {
    border: 1px solid var(--border);
    background: var(--card);
    border-radius: 10px;
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    cursor: pointer;
  }
  .kinds label.on {
    border-color: var(--accent);
  }
  .kinds input {
    display: none;
  }
  .kinds span {
    color: var(--muted);
    font-size: 0.82em;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .field span {
    font-size: 0.85em;
    color: var(--muted);
  }
  .field input {
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 10px;
  }
  .error {
    color: var(--danger);
    margin: 0;
  }
  .small {
    font-size: 0.82em;
  }
  @media (max-width: 700px) {
    .kinds {
      grid-template-columns: 1fr;
    }
  }
</style>
