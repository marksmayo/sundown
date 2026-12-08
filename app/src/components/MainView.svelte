<script lang="ts">
  import AnalyticsCard from './AnalyticsCard.svelte';
  import Header from './Header.svelte';
  import PresetsCard from './PresetsCard.svelte';
  import RhythmCard from './RhythmCard.svelte';
  import RoutinesCard from './RoutinesCard.svelte';
  import TemperatureCard from './TemperatureCard.svelte';
  import WakeCard from './WakeCard.svelte';
  import WarningBanner from './WarningBanner.svelte';
  import type { AppState } from '../lib/store.svelte';

  let { app }: { app: AppState } = $props();
</script>

<div class="view">
  <Header {app} />
  <WarningBanner {app} />
  <RhythmCard {app} />
  <div class="pair">
    <TemperatureCard {app} />
    <PresetsCard {app} />
  </div>
  <WakeCard {app} />
  {#if app.settings?.sleepInsights !== false}<AnalyticsCard {app} />{/if}
  <RoutinesCard {app} />
</div>

<style>
  .view {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .pair {
    display: grid;
    grid-template-columns: 1.42fr 1fr;
    gap: 16px;
  }
</style>
