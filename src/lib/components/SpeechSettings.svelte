<script lang="ts">
  // Settings for lyrics written by listening to the song.
  import { settings } from '../state.svelte';
  import { speech } from '../speech.svelte';
  import Icon from './Icon.svelte';

  const LANGUAGES = {
    ar: 'Arabic',
    he: 'Hebrew',
    en: 'English',
    fr: 'French',
    de: 'German',
    es: 'Spanish',
    it: 'Italian',
    pt: 'Portuguese',
    ru: 'Russian',
    tr: 'Turkish',
    hi: 'Hindi',
    ja: 'Japanese',
    ko: 'Korean',
    zh: 'Chinese',
  };

  speech.refresh();
  const builtIn = $derived(speech.models.length > 0);
  $effect(() => {
    if (settings.speech === 'ollama') speech.findOllama();
    if (settings.speech === 'melody' && settings.speechGpu) speech.findGpu();
  });
</script>

<div class="speech">
  <label class="field">
    <span>Write lyrics by listening to the song</span>
    <select bind:value={settings.speech}>
      <option value="off">Off</option>
      {#if builtIn}<option value="melody">With a model in Melody</option>{/if}
      <option value="ollama">With Ollama</option>
    </select>
  </label>
  <p class="muted small">
    For songs nobody has written lyrics for, and for lyrics whose timing is wrong or missing. A
    speech model listens on
    {builtIn ? 'your computer, and the song never leaves it' : 'your computer, through Ollama'}. It
    can mishear words, and a song takes from under a minute to several minutes.
  </p>

  {#if settings.speech === 'melody'}
    <ul>
      {#each speech.models as m (m.id)}
        {@const loading = speech.download?.id === m.id}
        <li class:on={m.ready && settings.speechModel === m.id}>
          <label>
            <input
              type="radio"
              name="speech-model"
              value={m.id}
              disabled={!m.ready}
              bind:group={settings.speechModel}
            />
            <span><b>{m.name}</b> <small class="muted">{m.mb} MB · {m.about}</small></span>
          </label>
          {#if loading}
            <span class="muted small" role="status">{speech.download?.percent}%</span>
            <button class="btn small" onclick={() => speech.stopDownload()}>Cancel</button>
          {:else if m.ready}
            <button class="btn small" onclick={() => speech.remove(m.id)}>Delete</button>
          {:else}
            <button
              class="btn small primary"
              disabled={!!speech.download}
              onclick={() => speech.get(m.id)}
            >
              <Icon name="import" size={14} /> Download
            </button>
          {/if}
        </li>
      {/each}
    </ul>
    <label class="field check">
      <input type="checkbox" bind:checked={settings.speechGpu} />
      <span>Use the graphics card (faster)</span>
    </label>
    {#if settings.speechGpu && speech.gpu?.crashed}
      <p class="trouble small" role="alert">
        Melody closed the last time it used the graphics card, so it uses the processor for now.
        Updating the graphics driver can help.
        <button class="btn small" onclick={() => speech.findGpu(true)}>Try the card again</button>
      </p>
    {:else if settings.speechGpu && speech.gpu}
      <p class="muted small">
        {speech.gpu.name
          ? `Uses ${speech.gpu.name}, or the processor if that doesn't work.`
          : 'No graphics card that can do this was found, so the processor does it.'}
      </p>
    {/if}
  {:else if settings.speech === 'ollama'}
    <label class="field">
      <span>Ollama address</span>
      <input
        bind:value={settings.ollamaAddress}
        onchange={() => speech.findOllama()}
        placeholder="http://localhost:11434"
        spellcheck="false"
      />
    </label>
    <div class="row">
      <label class="field grow">
        <span>Model</span>
        <select bind:value={settings.ollamaModel}>
          <option value="">Pick a model</option>
          {#each speech.ollama as m (m.name)}
            <option value={m.name}>{m.name}{m.audio ? '' : ' (probably can’t listen)'}</option>
          {/each}
        </select>
      </label>
      <button class="btn" disabled={speech.looking} onclick={() => speech.findOllama()}>
        <Icon name="refresh" size={14} />
        {speech.looking ? 'Looking…' : 'Look again'}
      </button>
    </div>
    {#if speech.ollamaError}
      <p class="trouble small" role="alert">{speech.ollamaError}</p>
    {:else if !speech.looking && !speech.ollama.some((m) => m.audio)}
      <p class="muted small">
        None of your models say they can listen. Get one with <code>ollama pull gemma4:e2b</code>.
      </p>
    {/if}
    <p class="muted small">
      {builtIn
        ? 'The model in Melody times each word; Ollama only gives a rough time for each line.'
        : 'Use the address of your computer, such as http://192.168.1.5:11434. Ollama there has to allow other devices.'}
    </p>
  {/if}

  {#if settings.speech !== 'off'}
    <label class="field">
      <span>Language of the songs</span>
      <select bind:value={settings.speechLanguage}>
        <option value="">Let the model tell</option>
        {#each Object.entries(LANGUAGES) as [id, name] (id)}
          <option value={id}>{name}</option>
        {/each}
      </select>
    </label>
    <label class="field check">
      <input type="checkbox" bind:checked={settings.speechAuto} />
      <span>Do it by itself when a playing song has no lyrics, or lyrics without timing</span>
    </label>
  {/if}
</div>

<style>
  .speech {
    display: flex;
    flex-direction: column;
    gap: 12px;
    margin: 16px 0;
    padding: 16px;
    border: 1px solid var(--border);
    border-radius: var(--radius-md);
    background: var(--card);
  }
  .speech .field:not(.check) {
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-width: 420px;
  }
  .check {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  p {
    margin: 0;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  li {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 12px;
    border: 1px solid var(--border);
    border-radius: 8px;
  }
  li.on {
    border-color: var(--accent);
  }
  li label {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 10px;
  }
  li label span {
    display: flex;
    flex-direction: column;
  }
  input[type='radio'] {
    accent-color: var(--accent);
  }
  .row {
    display: flex;
    align-items: flex-end;
    gap: 8px;
  }
  .grow {
    flex: 1;
  }
  .small {
    font-size: 0.85em;
  }
  .trouble {
    color: var(--danger);
  }
</style>
