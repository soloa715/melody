<script lang="ts">
  import { ui } from '../ui.svelte';
  import { player } from '../player.svelte';
  import { nav } from '../state.svelte';
  import { EQ_FREQUENCIES, EQ_PRESETS, sleepLabel } from '../audio';
  import { formatTime } from '../format';
  import Icon from './Icon.svelte';

  const fx = $derived(player.fx);
  const label = (f: number) => (f >= 1000 ? `${f / 1000}k` : `${f}`);
  const SLEEP = [15, 30, 45, 60, 90];
  const SPEEDS = [0.75, 1, 1.25, 1.5, 2];

  // Re-render the sleep countdown every second.
  let now = $state(Date.now());
  $effect(() => {
    const t = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(t);
  });
</script>

<aside class="sound" class:compact={ui.compact} aria-label="Sound settings">
  <header>
    <h2>Sound</h2>
    <button class="icon" aria-label="Close sound settings" onclick={() => (nav.soundOpen = false)}>
      <Icon name="close" size={18} />
    </button>
  </header>

  <div class="body">
    <section>
      <div class="row">
        <h3>Equalizer</h3>
        <label class="switch">
          <input
            type="checkbox"
            checked={fx.eqOn}
            onchange={(e) => player.setEqOn(e.currentTarget.checked)}
          />
          <span>{fx.eqOn ? 'On' : 'Off'}</span>
        </label>
      </div>
      <select
        aria-label="Equalizer preset"
        value={fx.preset}
        onchange={(e) => player.setPreset(e.currentTarget.value)}
      >
        {#if fx.preset === 'Custom'}<option value="Custom">Custom</option>{/if}
        {#each Object.keys(EQ_PRESETS) as p}<option value={p}>{p}</option>{/each}
      </select>
      <div class="bands" class:off={!fx.eqOn}>
        {#each EQ_FREQUENCIES as f, i}
          <label class="band">
            <span class="db">{fx.eq[i] > 0 ? '+' : ''}{fx.eq[i]}</span>
            <input
              type="range"
              min="-12"
              max="12"
              step="1"
              value={fx.eq[i]}
              aria-label={`${label(f)} Hz`}
              oninput={(e) => player.setEqBand(i, Number(e.currentTarget.value))}
            />
            <span class="hz">{label(f)}</span>
          </label>
        {/each}
      </div>
      <label class="slider">
        <span>Preamp {fx.preamp > 0 ? '+' : ''}{fx.preamp} dB</span>
        <input
          type="range"
          min="-12"
          max="6"
          step="1"
          value={fx.preamp}
          oninput={(e) => player.setPreampDb(Number(e.currentTarget.value))}
        />
      </label>
    </section>

    <section>
      <h3>Between songs</h3>
      <label class="slider">
        <span>Crossfade: {fx.crossfade ? `${fx.crossfade} s` : 'off'}</span>
        <input
          type="range"
          min="0"
          max="12"
          step="1"
          value={fx.crossfade}
          oninput={(e) => player.setCrossfade(Number(e.currentTarget.value))}
        />
      </label>
      <label class="check">
        <input
          type="checkbox"
          checked={fx.gapless}
          onchange={(e) => player.setGapless(e.currentTarget.checked)}
        />
        <span>Gapless playback (no silence between songs)</span>
      </label>
      <label class="check">
        <input
          type="checkbox"
          checked={fx.vibe}
          onchange={(e) => player.setVibe(e.currentTarget.checked)}
        />
        <span>Same vibe (a song you pick on its own is followed by songs like it)</span>
      </label>
      <label class="check">
        <input
          type="checkbox"
          checked={fx.autoDj}
          onchange={(e) => player.setAutoDj(e.currentTarget.checked)}
        />
        <span>Auto DJ (keep playing similar songs when a playlist or album ends)</span>
      </label>
    </section>

    <section>
      <h3>Volume levelling</h3>
      <select
        aria-label="ReplayGain"
        value={fx.replayGain}
        onchange={(e) =>
          player.setReplayGain(e.currentTarget.value as 'off' | 'track' | 'album', fx.rgPreamp)}
      >
        <option value="off">Off</option>
        <option value="track">Same volume for every song</option>
        <option value="album">Same volume, keep differences inside albums</option>
      </select>
      {#if fx.replayGain !== 'off'}
        <label class="slider">
          <span>Adjust {fx.rgPreamp > 0 ? '+' : ''}{fx.rgPreamp} dB</span>
          <input
            type="range"
            min="-12"
            max="6"
            step="1"
            value={fx.rgPreamp}
            oninput={(e) => player.setReplayGain(fx.replayGain, Number(e.currentTarget.value))}
          />
        </label>
        <p class="muted small">
          Uses the loudness saved in your files or on your server. Melody measures all other songs
          the first time they play, so those are exact from the second time on.
        </p>
      {/if}
    </section>

    <section>
      <div class="row">
        <h3>Karaoke</h3>
        <label class="switch">
          <input
            type="checkbox"
            checked={fx.karaoke > 0}
            onchange={(e) => player.setKaraoke(e.currentTarget.checked ? 1 : 0)}
          />
          <span>{fx.karaoke > 0 ? 'On' : 'Off'}</span>
        </label>
      </div>
      {#if fx.karaoke > 0}
        <label class="slider">
          <span>Voice taken out: {Math.round(fx.karaoke * 100)}%</span>
          <input
            type="range"
            min="0.2"
            max="1"
            step="0.05"
            value={fx.karaoke}
            oninput={(e) => player.setKaraoke(Number(e.currentTarget.value))}
          />
        </label>
      {/if}
      <p class="muted small">
        Turns the singer down so you can sing along. It works best on stereo studio recordings; old
        or live ones may lose more than the voice.
      </p>
    </section>

    <section>
      <h3>Speed</h3>
      <label class="slider">
        <span>{fx.speed.toFixed(2)}×</span>
        <input
          type="range"
          min="0.5"
          max="2"
          step="0.05"
          value={fx.speed}
          oninput={(e) => player.setSpeed(Number(e.currentTarget.value))}
        />
      </label>
      <div class="chips">
        {#each SPEEDS as s}
          <button class="chip" class:on={fx.speed === s} onclick={() => player.setSpeed(s)}
            >{s}×</button
          >
        {/each}
      </div>
    </section>

    <section>
      <h3>A-B loop</h3>
      <div class="row">
        <button class="btn" onclick={() => player.cycleLoop()}>
          {player.loopA === null
            ? 'Set start (A)'
            : player.loopB === null
              ? 'Set end (B)'
              : 'Clear loop'}
        </button>
        {#if player.loopA !== null}
          <span class="muted">
            {formatTime(player.loopA)} → {player.loopB !== null ? formatTime(player.loopB) : '…'}
          </span>
        {/if}
      </div>
      <p class="muted small">Repeats part of a song, for practising or learning lyrics.</p>
    </section>

    <section>
      <h3>Sleep timer</h3>
      <div class="chips">
        {#each SLEEP as m}
          <button class="chip" onclick={() => player.setSleep(m)}>{m} min</button>
        {/each}
        <button
          class="chip"
          class:on={player.sleepEndOfTrack}
          onclick={() => player.setSleep('track')}>End of song</button
        >
      </div>
      {#if player.sleepAt !== null || player.sleepEndOfTrack}
        <div class="row">
          <span>
            <Icon name="moon" size={14} />
            {player.sleepEndOfTrack
              ? 'Stops after this song'
              : `Stops in ${sleepLabel(Math.max(0, (player.sleepAt ?? now) - now))}`}
          </span>
          <button class="btn small" onclick={() => player.setSleep(null)}>Cancel</button>
        </div>
      {/if}
    </section>

    <section>
      <h3>Visualizer</h3>
      <div class="chips">
        {#each [['off', 'Off'], ['bars', 'Bars'], ['wave', 'Wave'], ['circle', 'Circle']] as [m, l]}
          <button
            class="chip"
            class:on={fx.visualizer === m}
            onclick={() => player.setVisualizer(m as 'off' | 'bars' | 'wave' | 'circle')}
            >{l}</button
          >
        {/each}
      </div>
      <p class="muted small">Shown on the Now Playing screen.</p>
    </section>
  </div>
</aside>

<style>
  .sound {
    width: 340px;
    border-left: 1px solid var(--border);
    background: var(--side);
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .compact {
    width: 100%;
    flex: 1;
    border: 0;
    background: none;
  }
  .compact h2 {
    font-size: 21px;
  }
  .compact header {
    padding: 0 12px 4px 20px;
  }
  .compact .body {
    padding: 0 20px 24px;
  }
  .compact h3 {
    font-size: 1em;
  }
  header {
    display: flex;
    align-items: center;
    padding: 14px 12px 8px 16px;
  }
  h2 {
    flex: 1;
    margin: 0;
    font-size: 1.1em;
  }
  .body {
    overflow-y: auto;
    padding: 0 16px 24px;
  }
  section {
    padding: 12px 0;
    border-bottom: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  h3 {
    margin: 0;
    font-size: 0.9em;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  select {
    background: var(--card);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 7px;
    color: inherit;
  }
  .bands {
    display: grid;
    grid-template-columns: repeat(10, 1fr);
    gap: 2px;
    transition: opacity 0.2s;
  }
  .bands.off {
    opacity: 0.45;
  }
  .band {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    font-size: 0.68em;
    color: var(--muted);
  }
  .band input {
    writing-mode: vertical-lr;
    direction: rtl;
    height: 110px;
    width: 18px;
    accent-color: var(--accent);
  }
  .slider {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 0.85em;
    color: var(--muted);
  }
  .slider input {
    accent-color: var(--accent);
  }
  .check,
  .switch {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 0.85em;
  }
  .switch input,
  .check input {
    accent-color: var(--accent);
  }
  .small {
    font-size: 0.8em;
    margin: 0;
  }
  .chips {
    margin: 0;
  }
</style>
