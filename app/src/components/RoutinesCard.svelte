<script lang="ts">
  import Icon from './Icon.svelte';
  import RoutineEditor from './RoutineEditor.svelte';
  import Toggle from './Toggle.svelte';
  import { DAY_LETTERS, DAY_NAMES, routineKelvin, routineWindow } from '../lib/format';
  import type { AppState } from '../lib/store.svelte';
  import type { Routine, Routines } from '../lib/types';

  let { app }: { app: AppState } = $props();
  const routines = $derived(app.settings?.routines ?? { days: [], items: [] });

  /** The routine being edited: an existing id, 'new', or nothing. */
  let editing = $state<string | null>(null);

  const blank = (): Routine => ({
    id: '',
    name: '',
    icon: 'moon',
    start: { kind: 'clock', time: 1260 },
    end: { kind: 'clock', time: 1380 },
    from: null,
    to: 2700,
    fadeMinutes: 30,
    enabled: true,
  });

  function update(change: (r: Routines) => void) {
    const next = structuredClone($state.snapshot(routines)) as Routines;
    change(next);
    app.updateRoutines(next);
  }

  function save(r: Routine) {
    update((next) => {
      if (editing === 'new') {
        let n = next.items.length + 1;
        while (next.items.some((x) => x.id === `routine-${n}`)) n++;
        next.items.push({ ...r, id: `routine-${n}` });
      } else {
        next.items = next.items.map((x) => (x.id === editing ? { ...r, id: x.id } : x));
      }
    });
    editing = null;
  }

  function remove(id: string) {
    update((next) => (next.items = next.items.filter((x) => x.id !== id)));
    editing = null;
  }

  const ICON_STYLE: Record<Routine['icon'], { bg: string; fg: string; border: string }> = {
    sun: { bg: '#12708c', fg: '#ffffff', border: '#12708c' },
    sunset: { bg: '#fde3d8', fg: '#c2502c', border: '#f3c3b1' },
    candle: { bg: '#b23b16', fg: '#ffffff', border: '#b23b16' },
    moon: { bg: '#2d3a5a', fg: '#ffffff', border: '#2d3a5a' },
  };
</script>

<section class="card">
  <div class="head">
    <div>
      <h2 class="card-title">Automated routine scheduler</h2>
      <p class="card-sub">Smooth transitions anchored to your solar clock</p>
    </div>
    <div class="controls">
      <div class="days" role="group" aria-label="Days routines run">
        {#each DAY_LETTERS as letter, i (i)}
          <button
            type="button"
            class="day"
            class:on={routines.days[i]}
            aria-pressed={routines.days[i] ?? false}
            aria-label={DAY_NAMES[i]}
            onclick={() => update((next) => (next.days[i] = !next.days[i]))}>{letter}</button
          >
        {/each}
      </div>
      <button type="button" class="btn btn-primary" onclick={() => (editing = 'new')}>
        <Icon name="plus" size={10} /> Add routine
      </button>
    </div>
  </div>

  {#if editing === 'new'}
    <RoutineEditor routine={blank()} onsave={save} oncancel={() => (editing = null)} />
  {/if}

  <ul class="list">
    {#each routines.items as r (r.id)}
      {@const style = ICON_STYLE[r.icon]}
      <li>
        {#if editing === r.id}
          <RoutineEditor routine={r} onsave={save} oncancel={() => (editing = null)} ondelete={() => remove(r.id)} />
        {:else}
          <div class="panel item" class:off={!r.enabled}>
            <span class="tile" style:background={style.bg} style:color={style.fg} style:border-color={style.border}>
              <Icon name={r.icon} size={12} />
            </span>
            <button type="button" class="text" title="Edit routine" onclick={() => (editing = r.id)}>
              <span class="name">{r.name}</span>
              <span class="window mono">{routineWindow(r)}</span>
            </button>
            <span class="chip mono">{routineKelvin(r)}</span>
            <Toggle
              checked={r.enabled}
              label="Enable {r.name}"
              onchange={(on) => update((next) => (next.items.find((x) => x.id === r.id)!.enabled = on))}
            />
          </div>
        {/if}
      </li>
    {:else}
      <li class="empty">No routines yet. Add one to schedule colour changes around your day.</li>
    {/each}
  </ul>
</section>

<style>
  .head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 12px;
  }
  .controls {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .days {
    display: flex;
    gap: 3px;
    border: 1px solid var(--line);
    border-radius: 999px;
    padding: 3px 4px;
    background: var(--card);
  }
  .day {
    width: 16px;
    height: 16px;
    border-radius: 50%;
    border: 1px solid #d9ece6;
    background: #fff;
    font-size: 7px;
    font-weight: 700;
    padding: 0;
    color: var(--muted);
  }
  .day.on {
    background: var(--mint);
    border-color: var(--mint);
    color: #1b4d44;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
  }
  .item.off {
    opacity: 0.65;
  }
  .tile {
    width: 22px;
    height: 22px;
    border-radius: 5px;
    border: 1px solid;
    display: grid;
    place-items: center;
    flex: none;
  }
  .text {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    border: none;
    background: none;
    padding: 0;
    text-align: left;
  }
  .name {
    font-size: 9.5px;
    font-weight: 700;
  }
  .window {
    font-size: 8px;
    color: var(--ink-2);
  }
  .chip {
    font-size: 8px;
    font-weight: 700;
    padding: 3px 7px;
  }
  .empty {
    font-size: 9px;
    color: var(--muted);
    padding: 8px 2px;
  }
</style>
