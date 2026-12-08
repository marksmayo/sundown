<script lang="ts">
  import Toggle from '../Toggle.svelte';
  import { speedLabel } from '../../lib/format';
  import { posToSpeed, speedToPos } from '../../lib/slider';
  import type { Settings } from '../../lib/types';

  let { draft = $bindable() }: { draft: Settings } = $props();
</script>

<section class="card">
  <h2 class="card-title">Display & transitions</h2>
  <p class="card-sub">Control how smoothly Sundown fades across Kelvin shifts</p>

  <div class="speed">
    <div class="speed-head">
      <span class="label">Transition speed</span>
      <span class="mono value">{speedLabel(draft.transitionSpeed)}</span>
    </div>
    <input
      type="range"
      min="0"
      max="1000"
      value={Math.round(speedToPos(draft.transitionSpeed) * 1000)}
      aria-label="Transition speed"
      aria-valuetext={speedLabel(draft.transitionSpeed)}
      oninput={(e) => (draft.transitionSpeed = posToSpeed(Number(e.currentTarget.value) / 1000))}
    />
    <div class="ticks"><span>Instant</span><span>Smooth (60s)</span><span>Slow (30m)</span></div>
  </div>

  <div class="row">
    <div>
      <p class="name">Launch at login</p>
      <p class="hint">Start quietly in menu bar or system tray</p>
    </div>
    <Toggle checked={draft.launchAtLogin} label="Launch at login" onchange={(v) => (draft.launchAtLogin = v)} />
  </div>
  <div class="row">
    <div>
      <p class="name">Match cursor warmth</p>
      <p class="hint">Blend hardware pointer with evening tint</p>
    </div>
    <Toggle checked={draft.matchCursorWarmth} label="Match cursor warmth" onchange={(v) => (draft.matchCursorWarmth = v)} />
  </div>
</section>

<style>
  .speed {
    margin-top: 18px;
    padding-bottom: 7px;
  }
  .speed-head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
  }
  .label {
    font-size: 8.5px;
    font-weight: 600;
  }
  .value {
    font-size: 9.5px;
    font-weight: 700;
    color: var(--rust-2);
  }
  input[type='range'] {
    appearance: none;
    -webkit-appearance: none;
    width: 100%;
    height: 14px;
    margin: 3px 0 0;
    background: transparent;
    cursor: pointer;
  }
  input[type='range']::-webkit-slider-runnable-track {
    height: 3px;
    border-radius: 2px;
    background: #e6e1dd;
  }
  input[type='range']::-moz-range-track {
    height: 3px;
    border-radius: 2px;
    background: #e6e1dd;
  }
  input[type='range']::-webkit-slider-thumb {
    -webkit-appearance: none;
    width: 12px;
    height: 12px;
    margin-top: -4.5px;
    border-radius: 50%;
    background: #f4f1ee;
    border: 1px solid #9d948e;
  }
  input[type='range']::-moz-range-thumb {
    width: 11px;
    height: 11px;
    border-radius: 50%;
    background: #f4f1ee;
    border: 1px solid #9d948e;
  }
  .ticks {
    display: flex;
    justify-content: space-between;
    font-size: 7.5px;
    color: var(--ink-2);
  }
  .row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    border-top: 1px solid var(--line-soft);
    padding: 7px 0 6px;
  }
  .row:last-child {
    padding-bottom: 0;
  }
  .name {
    margin: 0;
    font-size: 10px;
    font-weight: 600;
  }
  .hint {
    margin: 1px 0 0;
    font-size: 7.5px;
    color: var(--ink-2);
  }
</style>
