<script lang="ts">
  import Icon from './Icon.svelte';
  import { coords, wallTime } from '../lib/format';
  import type { AppState } from '../lib/store.svelte';

  let { app }: { app: AppState } = $props();
  const status = $derived(app.status);
  const wake = $derived(app.settings?.wakeTime ?? status?.wakeTime ?? 420);
</script>

<section class="card row">
  <div class="wake">
    <div class="stepper">
      <button type="button" aria-label="Earlier wake time" onclick={() => app.stepWake(-15)}><Icon name="minus" size={10} /></button>
      <span class="mono time">{wallTime(wake)}</span>
      <button type="button" aria-label="Later wake time" onclick={() => app.stepWake(15)}><Icon name="plus" size={10} /></button>
    </div>
    <span class="text">is my earliest wake time</span>
  </div>
  {#if status}
    <div class="loc">
      <span class="city">{status.locationName ?? (status.locationIsEstimate ? 'Estimated location' : 'Custom location')}</span>
      <button type="button" class="coords mono" title="Change location" onclick={() => (app.view = 'settings')}>
        <Icon name="navigate" size={9} />
        {coords(status.location)}
      </button>
    </div>
  {/if}
</section>

<style>
  .row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 10px 16px;
  }
  .wake {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .stepper {
    display: flex;
    align-items: center;
    gap: 10px;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: var(--panel);
    padding: 5px 9px;
  }
  .stepper button {
    border: none;
    background: none;
    padding: 2px;
    display: grid;
    place-items: center;
    border-radius: 4px;
  }
  .stepper button:hover {
    background: #eadfd9;
  }
  .time {
    font-size: 10px;
    font-weight: 700;
    min-width: 52px;
    text-align: center;
  }
  .text {
    font-size: 9.5px;
    color: var(--ink-2);
  }
  .loc {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .city {
    font-size: 8.5px;
    color: var(--ink-2);
  }
  .coords {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    border: none;
    background: var(--mint);
    color: #18413a;
    border-radius: 999px;
    padding: 5px 11px;
    font-size: 8.5px;
    font-weight: 600;
  }
</style>
