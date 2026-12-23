<script lang="ts">
  // A range slider that only commits on release, so dragging doesn't stutter playback.
  let {
    value,
    max,
    onchange,
    label,
    step = 0.1,
    live = false,
  }: {
    value: number;
    max: number;
    onchange: (v: number) => void;
    label: string;
    step?: number;
    /** Follow the finger, for volume. */
    live?: boolean;
  } = $props();

  let dragging = $state(false);
  let local = $state(0);
  let shown = $derived(dragging ? local : value);
  let pct = $derived(max > 0 ? Math.min(100, (shown / max) * 100) : 0);
</script>

<input
  type="range"
  min="0"
  max={max || 1}
  {step}
  value={shown}
  aria-label={label}
  style:--pct="{pct}%"
  oninput={(e) => {
    dragging = true;
    local = +e.currentTarget.value;
    if (live) onchange(local);
  }}
  onchange={(e) => {
    dragging = false;
    onchange(+e.currentTarget.value);
  }}
/>

<style>
  input {
    -webkit-appearance: none;
    appearance: none;
    width: 100%;
    height: 16px;
    background: transparent;
    cursor: pointer;
    margin: 0;
  }
  input::-webkit-slider-runnable-track {
    height: 4px;
    border-radius: 2px;
    background: linear-gradient(to right, var(--fg) var(--pct), var(--track) var(--pct));
  }
  input:hover::-webkit-slider-runnable-track {
    background: linear-gradient(to right, var(--accent) var(--pct), var(--track) var(--pct));
  }
  input::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 12px;
    height: 12px;
    border-radius: 50%;
    background: var(--fg);
    margin-top: -4px;
    opacity: 0;
    transition: opacity 0.15s;
  }
  input:hover::-webkit-slider-thumb,
  input:focus-visible::-webkit-slider-thumb {
    opacity: 1;
  }
  input::-moz-range-track {
    height: 4px;
    border-radius: 2px;
    background: var(--track);
  }
  input::-moz-range-progress {
    height: 4px;
    border-radius: 2px;
    background: var(--fg);
  }
  input::-moz-range-thumb {
    width: 12px;
    height: 12px;
    border: none;
    border-radius: 50%;
    background: var(--fg);
  }
</style>
