<script lang="ts">
  import { delta, duration, kelvin, shortDate, wallTime, weekday } from '../lib/format';
  import type { AppState } from '../lib/store.svelte';
  import type { NightSummary } from '../lib/types';

  let { app }: { app: AppState } = $props();

  const trends = $derived(app.trends);
  const days = $derived(app.trendDays);
  const nights = $derived(trends?.nights ?? []);
  const hasData = $derived(nights.some((n) => n.quality !== 'noData'));
  let picked = $state<string | null>(null);
  const selected = $derived(
    nights.find((n) => n.night === picked) ?? [...nights].reverse().find((n) => n.quality !== 'noData') ?? null,
  );
  const maxMinutes = $derived(Math.max(540, ...nights.map((n) => n.sleepMinutes ?? 0)));

  const height = (n: NightSummary) => (n.sleepMinutes ? Math.max(8, (n.sleepMinutes / maxMinutes) * 100) : 8);
  const label = (n: NightSummary, i: number) =>
    days <= 7 ? weekday(n.night) : i % 5 === 4 || i === nights.length - 1 ? shortDate(n.night) : '';
  const describe = (n: NightSummary) =>
    [weekday(n.night), n.sleepMinutes !== null ? duration(n.sleepMinutes) : 'no data', n.avgKelvin !== null ? `${kelvin(n.avgKelvin)} avg` : null]
      .filter(Boolean)
      .join(' · ');
</script>

<section class="card">
  <div class="head">
    <div>
      <h2 class="card-title">Daily sleep analytics & trends</h2>
      <p class="card-sub">{days}-day evening wind-down & melatonin protection</p>
    </div>
    <div class="segmented" role="group" aria-label="Range">
      {#each [7, 30] as d (d)}
        <button type="button" class:on={days === d} aria-pressed={days === d} onclick={() => app.setTrendDays(d)}>{d} Days</button>
      {/each}
    </div>
  </div>

  <div class="stats">
    <div class="panel stat">
      <p class="stat-label">Avg sleep window</p>
      <p class="stat-value mono">{trends?.avgSleepMinutes != null ? duration(trends.avgSleepMinutes) : '—'}</p>
      <p class="stat-sub teal">
        {trends?.sleepDeltaMinutes != null ? `${delta(trends.sleepDeltaMinutes)} vs prior ${days === 7 ? 'week' : 'month'}` : 'Building your baseline'}
      </p>
    </div>
    <div class="panel stat">
      <p class="stat-label">Blue-light shield</p>
      <p class="stat-value mono">{trends?.shieldPercent != null ? `${trends.shieldPercent}%` : '—'}</p>
      <p class="stat-sub">{trends?.warmBy != null ? `Warmth active by ${wallTime(trends.warmBy)}` : 'No evenings recorded yet'}</p>
    </div>
    <div class="panel stat">
      <p class="stat-label">Wind-down streak</p>
      <p class="stat-value mono">{trends?.streakNights ?? 0} {trends?.streakNights === 1 ? 'night' : 'nights'}</p>
      <p class="stat-sub rust">Consistent {wallTime(app.settings?.wakeTime ?? 420)} wake</p>
    </div>
  </div>

  <div class="panel bars-panel">
    <div class="bars-head">
      <span>Nightly duration & evening warmth</span>
      <span class="mono sel">{selected ? describe(selected) : ''}</span>
    </div>
    {#if hasData}
      <div class="bars" class:dense={days > 7}>
        {#each nights as n, i (n.night)}
          <button
            type="button"
            class="bar-col"
            aria-label={describe(n)}
            aria-pressed={selected?.night === n.night}
            onclick={() => (picked = n.night)}
          >
            <span class="track">
              <span class="bar {n.quality}" class:selected={selected?.night === n.night} style:height="{height(n)}%"></span>
            </span>
            <span class="day mono">{label(n, i)}</span>
          </button>
        {/each}
      </div>
    {:else}
      <p class="empty">Sundown learns your evenings on this device as you use it. Check back after a night or two.</p>
    {/if}
  </div>
</section>

<style>
  .head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    margin-bottom: 12px;
  }
  .segmented {
    display: flex;
    border: 1px solid var(--line);
    border-radius: 999px;
    padding: 3px;
    background: var(--panel);
  }
  .segmented button {
    border: none;
    background: none;
    border-radius: 999px;
    padding: 5px 10px;
    font-size: 8.5px;
    font-weight: 700;
    color: var(--ink-2);
  }
  .segmented button.on {
    background: var(--rust);
    color: #fff;
  }
  .stats {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 10px;
    margin-bottom: 14px;
  }
  .stat {
    padding: 10px 10px 10px;
  }
  .stat p {
    margin: 0;
  }
  .stat-label {
    font-size: 8.5px;
    font-weight: 600;
  }
  .stat-value {
    margin-top: 6px !important;
    font-size: 16px;
    font-weight: 700;
    letter-spacing: -0.01em;
  }
  .stat-sub {
    margin-top: 4px !important;
    font-size: 7.5px;
    color: var(--ink-2);
  }
  .teal {
    color: #1c6f6f;
  }
  .rust {
    color: var(--rust);
  }
  .bars-panel {
    padding: 10px 10px 8px;
  }
  .bars-head {
    display: flex;
    justify-content: space-between;
    font-size: 8px;
    font-weight: 600;
  }
  .sel {
    font-weight: 700;
  }
  .bars {
    display: flex;
    justify-content: space-around;
    align-items: stretch;
    height: 82px;
    margin-top: 12px;
  }
  .bar-col {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
    border: none;
    background: none;
    padding: 0;
  }
  .track {
    flex: 1;
    width: 100%;
    display: flex;
    align-items: flex-end;
    justify-content: center;
  }
  .bar {
    width: 26px;
    border-radius: 3px;
    border: 1px solid #e8b9a9;
  }
  .dense .bar {
    width: 70%;
    max-width: 12px;
  }
  .bar.good {
    background: var(--mint);
  }
  .bar.short {
    background: var(--rust-soft);
  }
  .bar.noData {
    background: transparent;
    border-style: dashed;
  }
  .bar.selected {
    background: var(--rust);
    border-color: var(--rust);
  }
  .day {
    font-size: 7.5px;
    color: var(--ink-2);
    height: 10px;
    white-space: nowrap;
  }
  .empty {
    margin: 18px 0 10px;
    font-size: 9px;
    color: var(--muted);
    text-align: center;
  }
</style>
