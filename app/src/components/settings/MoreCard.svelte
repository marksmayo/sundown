<script lang="ts">
  import Toggle from '../Toggle.svelte';
  import type { Settings } from '../../lib/types';

  let { draft = $bindable() }: { draft: Settings } = $props();

  type Flag = 'bedtimeMode' | 'sleepInsights' | 'darkModeAtSunset' | 'disableFullscreen' | 'backwardsAlarm' | 'watchdog';
  const ROWS: [Flag, string, string][] = [
    ['bedtimeMode', 'Bedtime mode', 'Warm further in the hours before you wake'],
    ['backwardsAlarm', 'Bedtime reminder', 'Tell me when it is time to wind down'],
    ['sleepInsights', 'Sleep insights', 'Learn my evenings, stored on this device only'],
    ['darkModeAtSunset', 'Dark theme at sunset', 'Switch the system theme with the sun'],
    ['disableFullscreen', 'Pause for fullscreen apps', 'Games and video keep their true colours'],
    ['watchdog', 'Guard against resets', 'Reapply if another app changes colours'],
  ];
</script>

<section class="card">
  <h2 class="card-title">Evening & sleep</h2>
  <p class="card-sub">Extra behaviours for nights, games and other colour tools</p>
  <div class="grid">
    {#each ROWS as [flag, name, hint] (flag)}
      <div class="row">
        <div>
          <p class="name">{name}</p>
          <p class="hint">{hint}</p>
        </div>
        <Toggle checked={draft[flag]} label={name} onchange={(v) => (draft[flag] = v)} />
      </div>
    {/each}
    <div class="row">
      <div>
        <p class="name">Keyboard shortcuts</p>
        <p class="hint">Alt+End pauses for an hour; Alt+PgUp/PgDn dims</p>
      </div>
      <Toggle checked={draft.hotkeys.enabled} label="Keyboard shortcuts" onchange={(v) => (draft.hotkeys.enabled = v)} />
    </div>
    <div class="row">
      <div>
        <p class="name">Hours of sleep</p>
        <p class="hint">Bedtime mode starts this long before you wake</p>
      </div>
      <input
        class="mono hours"
        type="number"
        min="4"
        max="12"
        step="0.5"
        aria-label="Hours of sleep"
        value={draft.sleepHours}
        onchange={(e) => (draft.sleepHours = Math.min(12, Math.max(4, Number(e.currentTarget.value) || 8)))}
      />
    </div>
  </div>
</section>

<style>
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    column-gap: 24px;
    margin-top: 8px;
  }
  .row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    border-top: 1px solid var(--line-soft);
    padding: 8px 0;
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
  .hours {
    width: 48px;
    font-size: 9.5px;
    border: 1px solid var(--line);
    border-radius: 6px;
    padding: 3px 5px;
    background: var(--panel);
  }
</style>
