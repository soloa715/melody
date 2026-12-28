<script lang="ts">
  // Settings → Your devices: pairing over Wi-Fi and Google Drive sync.
  import { api } from '../api';
  import { devices } from '../sync.svelte';
  import { toast } from '../state.svelte';
  import Icon from './Icon.svelte';
  import SettingsGroup from './SettingsGroup.svelte';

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

  let signingIn = $state(false);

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
      await api.driveSignIn();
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
</script>

<SettingsGroup
  id="devices"
  page="devices"
  words="main second client server wifi pairing code google drive sync phone computer name"
  title="Your devices"
  icon="devices"
  hint="Sync and play between phone and computer"
>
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

  {#if lan?.enabled}
    <h3>Main phone</h3>
    <p class="muted small">
      One phone can get its songs from another: the main phone sends the music, the second one plays
      it. The second one needs no internet of its own. Connect it to the main phone's hotspot, or
      over Bluetooth: turn on Bluetooth tethering on the main phone, and Internet access for it in
      the second phone's Bluetooth settings.
    </p>
    <label class="field check">
      <input
        type="checkbox"
        checked={lan.sharing}
        onchange={(e) => devices.share(e.currentTarget.checked)}
      />
      <span>This is the main phone. My other devices can play its songs</span>
    </label>
    {#if !lan.sharing}
      {#each lan.peers as p (p.id)}
        {@const mine = lan.main === p.id}
        <div class="item">
          <Icon name="music" size={18} />
          <div class="grow">
            <b>{mine ? `Playing from ${p.name}` : p.name}</b>
            <span class="muted small">
              {#if mine && !p.online}
                Not connected, so this device finds songs by itself
              {:else if p.online && !p.shares}
                Turn on “This is the main phone” there first
              {:else if mine}
                Songs come from there and play here
              {:else}
                Get songs from there and play them here
              {/if}
            </span>
          </div>
          {#if mine}
            <button class="btn" onclick={() => devices.playFrom(null)}>Stop</button>
          {:else}
            <button class="btn primary" disabled={!p.shares} onclick={() => devices.playFrom(p)}>
              Play from it
            </button>
          {/if}
        </div>
      {:else}
        <p class="muted small">Pair your phones above first.</p>
      {/each}
    {/if}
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
  {:else if drive?.available}
    <p class="muted small">
      Sync even when your devices aren't on the same network. Sign in once here; devices paired over
      Wi-Fi get it automatically. Melody can only see its own hidden folder in your Drive.
    </p>
    <div class="row-btns">
      <button class="btn primary" onclick={signIn} disabled={signingIn}>
        {signingIn ? 'Finish signing in in your browser…' : 'Sign in with Google'}
      </button>
    </div>
  {:else}
    <p class="muted small">
      This version of Melody was built without Google Drive sync. Syncing over Wi-Fi works.
    </p>
  {/if}
</SettingsGroup>

<style>
  h3 {
    margin: 22px 0 6px;
    font-size: 0.95em;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    background: var(--raised);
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
  .row-btns {
    display: flex;
    gap: 8px;
    margin-top: 10px;
  }
</style>
