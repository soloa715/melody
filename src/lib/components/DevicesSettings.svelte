<script lang="ts">
  // Settings → Your devices: pairing over Wi-Fi and Google Drive sync.
  import { api } from '../api';
  import { devices } from '../sync.svelte';
  import { toast } from '../state.svelte';
  import { openUrl } from '@tauri-apps/plugin-opener';
  import Icon from './Icon.svelte';

  $effect(() => devices.watch());

  const lan = $derived(devices.status?.lan);
  const drive = $derived(devices.status?.drive);

  let name = $state('');
  let nameLoaded = false;
  $effect(() => {
    if (lan && !nameLoaded) {
      name = lan.name;
      nameLoaded = true;
    }
  });

  let pairing = $state<string | null>(null);
  let code = $state('');
  let busy = $state(false);

  let clientId = $state('');
  let clientSecret = $state('');
  let signingIn = $state(false);
  let showSetup = $state(false);
  $effect(() => {
    if (drive?.client_id && !clientId) clientId = drive.client_id;
  });

  async function saveName() {
    await api.syncSetName(name);
    devices.refresh();
  }

  async function showCode() {
    await api.syncPairCode();
    devices.refresh();
  }

  async function pair() {
    if (!pairing) return;
    busy = true;
    try {
      const who = await api.syncPair(pairing, code);
      toast(`Paired with ${who}`);
      pairing = null;
      code = '';
      devices.refresh();
    } catch (e) {
      toast(String(e));
    } finally {
      busy = false;
    }
  }

  async function unpair(id: string, who: string) {
    if (!confirm(`Stop syncing with ${who}?`)) return;
    await api.syncUnpair(id);
    devices.refresh();
  }

  async function signIn() {
    signingIn = true;
    try {
      await api.driveSignIn(clientId, clientSecret);
      clientSecret = '';
      toast('Google Drive connected');
      devices.refresh();
    } catch (e) {
      toast(String(e));
    } finally {
      signingIn = false;
    }
  }

  async function driveSync() {
    await api.driveSync().catch((e) => toast(String(e)));
    devices.refresh();
  }

  function when(at: number | null | undefined) {
    if (!at) return 'not yet';
    const s = Date.now() / 1000 - at;
    if (s < 60) return 'just now';
    if (s < 3600) return `${Math.round(s / 60)} min ago`;
    return new Date(at * 1000).toLocaleString();
  }

  const open = (url: string) => openUrl(url).catch(() => window.open(url, '_blank'));
</script>

<section id="devices">
  <h2>Your devices</h2>
  <p class="muted">
    Playlists, liked songs, saved songs and play history stay the same on your computer and your
    phone. You can also move what's playing from one to the other.
  </p>

  <label class="field">
    <span>This device's name</span>
    <input bind:value={name} onchange={saveName} placeholder="My computer" />
  </label>

  <h3>On the same Wi-Fi</h3>
  <label class="field check">
    <input
      type="checkbox"
      checked={lan?.enabled ?? true}
      onchange={async (e) => {
        await api.syncSetLan(e.currentTarget.checked);
        devices.refresh();
      }}
    />
    <span>Find my other devices on this network and sync with them</span>
  </label>

  {#if lan?.enabled}
    {#each lan.peers as p (p.id)}
      <div class="item">
        <Icon name="devices" size={18} />
        <div class="grow">
          <b>{p.name}</b>
          <span class="muted small">
            {p.online ? 'Connected' : 'Not on this Wi-Fi right now'} · synced {when(p.last_sync)}
            {#if p.error && !p.online}· {p.error}{/if}
          </span>
        </div>
        <button class="btn" onclick={() => unpair(p.id, p.name)}>Remove</button>
      </div>
    {/each}

    {#each lan.nearby as n (n.id)}
      <div class="item">
        <Icon name="devices" size={18} />
        <div class="grow">
          <b>{n.name}</b>
          <span class="muted small">Nearby, not paired</span>
        </div>
        {#if pairing === n.id}
          <form
            class="pair"
            onsubmit={(e) => {
              e.preventDefault();
              pair();
            }}
          >
            <input
              bind:value={code}
              inputmode="numeric"
              maxlength="6"
              placeholder="Code"
              aria-label="Code shown on {n.name}"
            />
            <button class="btn primary" disabled={busy || code.length !== 6}>Pair</button>
          </form>
        {:else}
          <button class="btn" onclick={() => ((pairing = n.id), (code = ''))}>Pair…</button>
        {/if}
      </div>
      {#if pairing === n.id}
        <p class="muted small">
          On {n.name}, open Settings → Your devices and press “Show a pairing code”, then type it
          here.
        </p>
      {/if}
    {/each}

    <div class="code-row">
      {#if lan.code}
        <div>
          <span class="muted small"
            >Pairing code (for {Math.ceil(lan.code_seconds / 60)} more min)</span
          >
          <div class="code">{lan.code.slice(0, 3)} {lan.code.slice(3)}</div>
        </div>
      {:else}
        <button class="btn" onclick={showCode}>Show a pairing code</button>
      {/if}
      <span class="muted small grow">
        To pair, open Melody on both devices on the same Wi-Fi. Show a code on one, then press Pair
        next to it on the other.
        {#if !lan.nearby.length && !lan.peers.length}
          No other devices found yet. If your computer asks, allow Melody on private networks.
        {/if}
      </span>
    </div>
  {/if}

  <h3>Anywhere, through Google Drive</h3>
  {#if drive?.signed_in}
    <div class="item">
      <Icon name="cloud" size={18} />
      <div class="grow">
        <b>Google Drive connected</b>
        <span class="muted small">
          {drive.busy ? 'Syncing…' : `Synced ${when(drive.last_sync)}`}
          {#if drive.devices.length}· with {drive.devices.map((d) => d.name).join(', ')}{/if}
        </span>
        {#if drive.error}<span class="error small">{drive.error}</span>{/if}
      </div>
      <button class="btn" onclick={driveSync} disabled={drive.busy}>Sync now</button>
      <button
        class="btn"
        onclick={async () => {
          await api.driveSignOut();
          devices.refresh();
        }}>Sign out</button
      >
    </div>
    <p class="muted small">
      Melody keeps one small file per device in a hidden app folder in your Drive. It can't see your
      other files.
    </p>
  {:else}
    <p class="muted small">
      Sync even when your devices aren't on the same network. You set this up once on one device;
      devices paired over Wi-Fi get it automatically.
      <button class="linkish" onclick={() => (showSetup = !showSetup)}>
        {showSetup ? 'Hide the steps' : 'How to set it up'}
      </button>
    </p>
    {#if showSetup}
      <ol class="steps small">
        <li>
          Open <button
            class="linkish"
            onclick={() => open('https://console.cloud.google.com/projectcreate')}
            >Google Cloud</button
          > and create a project (any name, it's free).
        </li>
        <li>
          Turn on the <button
            class="linkish"
            onclick={() =>
              open('https://console.cloud.google.com/apis/library/drive.googleapis.com')}
            >Google Drive API</button
          >.
        </li>
        <li>
          Under <button
            class="linkish"
            onclick={() => open('https://console.cloud.google.com/auth/branding')}
            >Google Auth Platform</button
          >, fill in the app name and your email. Choose “External”, then under Audience press
          “Publish app” so the sign-in doesn't expire after a week.
        </li>
        <li>
          Under <button
            class="linkish"
            onclick={() => open('https://console.cloud.google.com/auth/clients')}>Clients</button
          >, create a client of type “Desktop app” and paste its client ID and client secret below.
        </li>
      </ol>
    {/if}
    <label class="field">
      <span>Client ID</span>
      <input bind:value={clientId} placeholder="….apps.googleusercontent.com" />
    </label>
    <label class="field">
      <span>Client secret</span>
      <input bind:value={clientSecret} type="password" placeholder="GOCSPX-…" />
    </label>
    <div class="row-btns">
      <button
        class="btn primary"
        onclick={signIn}
        disabled={signingIn || !clientId.trim() || !clientSecret.trim()}
      >
        {signingIn ? 'Finish signing in in your browser…' : 'Sign in with Google'}
      </button>
    </div>
  {/if}
</section>

<style>
  h3 {
    margin: 22px 0 6px;
    font-size: 0.95em;
  }
  .field {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 10px 0;
    border-bottom: 1px solid var(--border);
  }
  .field.check {
    justify-content: flex-start;
  }
  .field input[type='checkbox'] {
    width: 18px;
    height: 18px;
    accent-color: var(--accent);
  }
  .field input:not([type='checkbox']) {
    min-width: 0;
    flex: 0 1 300px;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 8px;
    margin: 8px 0;
    flex-wrap: wrap;
  }
  .grow {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .pair {
    display: flex;
    gap: 6px;
  }
  .pair input {
    width: 90px;
    letter-spacing: 0.2em;
  }
  .code-row {
    display: flex;
    align-items: center;
    gap: 16px;
    margin-top: 10px;
    flex-wrap: wrap;
  }
  .code {
    font-family: 'JetBrains Mono', ui-monospace, monospace;
    font-size: 1.8em;
    letter-spacing: 0.12em;
    color: var(--accent);
  }
  .small {
    font-size: 0.85em;
  }
  .error {
    color: var(--danger);
  }
  .steps {
    margin: 8px 0;
    padding-left: 20px;
    color: var(--muted);
    line-height: 1.6;
  }
  .linkish {
    color: var(--accent);
    text-decoration: underline;
  }
  .row-btns {
    display: flex;
    gap: 8px;
    margin-top: 10px;
  }
</style>
