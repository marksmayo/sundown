<script lang="ts">
  import Icon from './Icon.svelte';
  import { areaPath, axisLabels, dayStart, gradientStops, kelvinAt, kelvinToY, smoothForecast, smoothPath, timeToX, toPoints, xToTime, type Box } from '../lib/chart';
  import { alertness, clockTime, relative } from '../lib/format';
  import type { AppState } from '../lib/store.svelte';

  let { app }: { app: AppState } = $props();

  const W = 520;
  const H = 94;
  const box: Box = { width: W, height: H, top: 22, bottom: 16 };

  const status = $derived(app.status);
  const now = $derived(new Date(status?.now ?? Date.now()));
  const start = $derived(dayStart(now));
  const shape = $derived(smoothForecast(app.forecast));
  const points = $derived(toPoints(shape, start, box));
  const line = $derived(smoothPath(points));
  const area = $derived(areaPath(points, H));
  const stroke = $derived(gradientStops(shape, start));
  const fill = $derived(gradientStops(shape, start, true));
  const labels = axisLabels(W);

  let scrub = $state<Date | null>(null);
  let svg: SVGSVGElement | undefined = $state();
  let lastSent = 0;

  const marker = $derived(scrub ?? now);
  const markerX = $derived(timeToX(marker, start, W));
  const markerY = $derived(kelvinToY(kelvinAt(shape, marker), box));
  const wakeX = $derived(status ? timeToX(new Date(start.getTime() + status.wakeTime * 60_000), start, W) : -1);

  const sunrise = $derived.by(() => {
    if (!status) return '';
    const t = status.todaySunrise ?? status.sun.previousSunrise;
    return t ? `Sunrise: ${relative(t, status.now)}` : 'No sunrise today';
  });

  function timeFromEvent(e: PointerEvent): Date {
    const rect = svg!.getBoundingClientRect();
    const x = rect.width > 0 ? ((e.clientX - rect.left) / rect.width) * W : 0;
    return xToTime(x, start, W);
  }

  function down(e: PointerEvent) {
    (e.currentTarget as Element).setPointerCapture?.(e.pointerId);
    scrub = timeFromEvent(e);
    lastSent = Date.now();
    app.preview(scrub);
  }

  function move(e: PointerEvent) {
    if (!scrub) return;
    scrub = timeFromEvent(e);
    if (Date.now() - lastSent >= 80) {
      lastSent = Date.now();
      app.preview(scrub);
    }
  }

  function up() {
    if (!scrub) return;
    scrub = null;
    app.preview(null);
  }

  function key(e: KeyboardEvent) {
    const step = e.key === 'ArrowRight' ? 15 : e.key === 'ArrowLeft' ? -15 : 0;
    if (step) {
      scrub = new Date((scrub ?? now).getTime() + step * 60_000);
      app.preview(scrub);
    } else if (e.key === 'Escape') {
      up();
    }
  }
</script>

<section class="card">
  <div class="head">
    <div>
      <h2 class="card-title">24-hour circadian rhythm</h2>
      <p class="card-sub">{sunrise} · Wake: {status ? relative(status.previousWake, status.now) : ''}</p>
    </div>
    {#if status}
      <span class="pill">
        <Icon name="bolt" size={9} />
        Circadian response: {status.circadian.percent}% · {alertness(status.circadian.alertness)}
      </span>
    {/if}
  </div>

  <div class="panel chart">
    <div class="plot">
    <svg
      bind:this={svg}
      viewBox="0 0 {W} {H}"
      preserveAspectRatio="none"
      role="slider"
      tabindex="0"
      aria-label="Preview the colour at any hour"
      aria-valuemin={0}
      aria-valuemax={1440}
      aria-valuenow={Math.round((marker.getTime() - start.getTime()) / 60_000)}
      aria-valuetext={clockTime(marker)}
      onpointerdown={down}
      onpointermove={move}
      onpointerup={up}
      onpointerleave={up}
      onkeydown={key}
    >
      <defs>
        <linearGradient id="rhythm-stroke" x1="0" x2="1" y1="0" y2="0">
          {#each stroke as s, i (i)}<stop offset={s.offset} stop-color={s.color} />{/each}
        </linearGradient>
        <linearGradient id="rhythm-fill" x1="0" x2="1" y1="0" y2="0">
          {#each fill as s, i (i)}<stop offset={s.offset} stop-color={s.color} />{/each}
        </linearGradient>
      </defs>
      <line class="grid" x1="0" x2={W} y1={H * 0.31} y2={H * 0.31} />
      <line class="grid" x1="0" x2={W} y1={H * 0.66} y2={H * 0.66} />
      <path d={area} fill="url(#rhythm-fill)" opacity="0.75" />
      <path d={line} fill="none" stroke="url(#rhythm-stroke)" stroke-width="2.2" vector-effect="non-scaling-stroke" />
      {#if wakeX >= 0}
        <line class="wake" x1={wakeX} x2={wakeX} y1="12" y2={H} />
        <text class="wake-label" x={wakeX + 4} y="18">Wake</text>
      {/if}
      <line class="now-line" x1={markerX} x2={markerX} y1={markerY} y2={H} />
    </svg>
    <div class="dot" style:left="{(markerX / W) * 100}%" style:top="{(markerY / H) * 100}%"></div>
    </div>
    <div class="axis mono">
      {#each labels as l (l.label)}<span style:left="{(l.x / W) * 100}%">{l.label}</span>{/each}
    </div>
    <div class="foot">
      <span>Drag or click anywhere on the curve to preview any hour</span>
      <span class="mono time">{clockTime(marker)}</span>
    </div>
  </div>
</section>

<style>
  .head {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    margin-bottom: 9px;
  }
  .pill {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    border: 1px solid var(--line);
    background: #fdf6f3;
    border-radius: 999px;
    padding: 4px 9px;
    font-size: 8.5px;
    font-weight: 600;
  }
  .chart {
    position: relative;
    padding: 10px 18px 9px;
  }
  svg {
    display: block;
    width: 100%;
    height: 94px;
    cursor: crosshair;
    touch-action: none;
    overflow: visible;
  }
  svg:focus-visible {
    outline: none;
  }
  .grid {
    stroke: #d9cfc9;
    stroke-dasharray: 2 4;
    vector-effect: non-scaling-stroke;
  }
  .wake {
    stroke: #2f6b6b;
    stroke-dasharray: 2 2;
    vector-effect: non-scaling-stroke;
  }
  .wake-label {
    font-size: 7px;
    font-weight: 600;
    fill: var(--ink-2);
  }
  .now-line {
    stroke: var(--rust-2);
    stroke-dasharray: 1.5 2.5;
    vector-effect: non-scaling-stroke;
  }
  .dot {
    position: absolute;
    width: 15px;
    height: 15px;
    border-radius: 50%;
    background: var(--orange);
    border: 2.5px solid #fff;
    box-shadow: 0 1px 4px rgb(150 47 16 / 0.35);
    transform: translate(-50%, -50%);
    pointer-events: none;
  }
  .plot {
    position: relative;
  }
  .axis {
    position: relative;
    height: 14px;
    margin-top: 6px;
    font-size: 7.5px;
    color: var(--ink-2);
  }
  .axis span {
    position: absolute;
    transform: translateX(-10%);
    white-space: nowrap;
  }
  .axis span:last-child {
    transform: translateX(-90%);
  }
  .foot {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    margin-top: 8px;
    font-size: 8px;
    color: var(--ink-2);
  }
  .time {
    font-size: 8.5px;
    font-weight: 700;
    color: var(--ink);
  }
</style>
