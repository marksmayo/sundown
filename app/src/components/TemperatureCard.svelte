<script lang="ts">
  import Icon from './Icon.svelte';
  import { KELVIN_MAX, KELVIN_MID, KELVIN_MIN, kelvinToPos, posToKelvin } from '../lib/slider';
  import type { AppState } from '../lib/store.svelte';

  let { app }: { app: AppState } = $props();
  const status = $derived(app.status);

  /** While dragging we show the slider's value, not the engine's. */
  let dragging = $state<number | null>(null);
  const shown = $derived(dragging ?? status?.kelvin ?? KELVIN_MAX);
  const name = $derived(dragging === null ? (status?.kelvinName ?? '') : nameFor(dragging));
  const darkroom = $derived(status?.effect === 'darkroom');

  function nameFor(k: number): string {
    if (k >= 6000) return 'Crisp Daylight';
    if (k >= 5000) return 'Sunlight';
    if (k >= 4000) return 'Soft White';
    if (k >= 3000) return 'Sunset';
    if (k >= 2400) return 'Incandescent';
    return 'Candle';
  }

  function input(e: Event) {
    dragging = posToKelvin(Number((e.currentTarget as HTMLInputElement).value) / 1000);
  }

  async function commit(e: Event) {
    const k = posToKelvin(Number((e.currentTarget as HTMLInputElement).value) / 1000);
    dragging = k;
    await app.setKelvin(k);
    dragging = null;
  }
</script>

<section class="card temp">
  <div class="top">
    <div>
      <p class="label">Color temperature</p>
      <p class="value"><span class="k">{shown}K</span> <span class="name">{name}</span></p>
      {#if status?.routine}<p class="routine">Set by “{status.routine}”</p>{/if}
    </div>
    <button
      type="button"
      class="mode"
      class:active={darkroom}
      aria-pressed={darkroom}
      aria-label="Darkroom mode"
      title="Darkroom mode: red on black for very dark rooms"
      onclick={() => app.toggleDarkroom()}
    >
      <Icon name={darkroom ? 'moon' : 'sun'} size={14} />
    </button>
  </div>

  <div class="slider">
    <input
      type="range"
      min="0"
      max="1000"
      step="1"
      value={Math.round(kelvinToPos(shown) * 1000)}
      aria-label="Colour temperature"
      aria-valuetext="{shown}K {name}"
      oninput={input}
      onchange={commit}
    />
  </div>
  <div class="ticks mono">
    <span>{KELVIN_MIN}K Candle</span>
    <span>{KELVIN_MID}K Sunset</span>
    <span>{KELVIN_MAX}K Daylight</span>
  </div>
</section>

<style>
  .temp {
    display: flex;
    flex-direction: column;
    justify-content: space-between;
  }
  .top {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
  }
  .label {
    margin: 0;
    font-size: 8.5px;
    font-weight: 600;
    color: var(--ink-2);
  }
  .value {
    margin: 6px 0 0;
    display: flex;
    align-items: baseline;
    gap: 4px;
  }
  .k {
    font-size: 25px;
    font-weight: 800;
    letter-spacing: -0.02em;
  }
  .name {
    font-size: 9px;
    color: var(--ink-2);
  }
  .routine {
    margin: 2px 0 0;
    font-size: 8px;
    color: var(--muted);
  }
  .mode {
    width: 32px;
    height: 32px;
    border-radius: 7px;
    border: 1px solid #b9cfdd;
    background: #eaf2f7;
    color: #3c789f;
    display: grid;
    place-items: center;
    padding: 0;
  }
  .mode.active {
    background: var(--rust);
    border-color: var(--rust);
    color: #fff;
  }
  .slider {
    margin-top: 30px;
  }
  input[type='range'] {
    appearance: none;
    -webkit-appearance: none;
    width: 100%;
    height: 22px;
    margin: 0;
    background: transparent;
    cursor: pointer;
  }
  input[type='range']::-webkit-slider-runnable-track {
    height: 6px;
    border-radius: 3px;
    background: linear-gradient(90deg, #c2502c 0%, #a83b18 25%, #e9dcd5 55%, #d8e3ea 75%, #4b8db5 100%);
  }
  input[type='range']::-moz-range-track {
    height: 6px;
    border-radius: 3px;
    background: linear-gradient(90deg, #c2502c 0%, #a83b18 25%, #e9dcd5 55%, #d8e3ea 75%, #4b8db5 100%);
  }
  input[type='range']::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 22px;
    height: 22px;
    margin-top: -8px;
    border-radius: 50%;
    background: #fff;
    border: 2px solid var(--rust);
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.15);
  }
  input[type='range']::-moz-range-thumb {
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: #fff;
    border: 2px solid var(--rust);
  }
  .ticks {
    display: flex;
    justify-content: space-between;
    margin-top: -4px;
    font-size: 7.5px;
    color: var(--ink-2);
  }
</style>
