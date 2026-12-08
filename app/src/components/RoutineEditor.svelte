<script lang="ts">
  import { untrack } from 'svelte';
  import type { Anchor, Routine, RoutineIcon } from '../lib/types';

  let {
    routine,
    onsave,
    oncancel,
    ondelete,
  }: { routine: Routine; onsave: (r: Routine) => void; oncancel: () => void; ondelete?: () => void } = $props();

  // The editor works on a copy taken when it opens.
  let draft = $state<Routine>(untrack(() => structuredClone($state.snapshot(routine)) as Routine));
  let fromEnabled = $state(untrack(() => routine.from !== null));

  const toTime = (m: number) => `${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}`;
  const fromTime = (s: string) => {
    const [h, m] = s.split(':').map(Number);
    return ((h ?? 0) * 60 + (m ?? 0)) % 1440;
  };

  function setKind(which: 'start' | 'end', kind: Anchor['kind']) {
    draft[which] = kind === 'clock' ? { kind, time: 1260 } : { kind, offsetMinutes: 0 };
  }

  function save(e: SubmitEvent) {
    e.preventDefault();
    const icon: RoutineIcon = draft.icon;
    onsave({
      ...draft,
      icon,
      name: draft.name.trim() || 'New routine',
      from: fromEnabled ? Math.round(draft.from ?? 6500) : null,
      to: Math.round(draft.to),
      fadeMinutes: Math.max(1, Math.round(draft.fadeMinutes)),
    });
  }
</script>

{#snippet anchor(which: 'start' | 'end', label: string)}
  {@const a = draft[which]}
  <label class="field">
    <span>{label}</span>
    <span class="inline">
      <select aria-label="{label} anchor" value={a.kind} onchange={(e) => setKind(which, e.currentTarget.value as Anchor['kind'])}>
        <option value="clock">Time</option>
        <option value="sunrise">Sunrise</option>
        <option value="sunset">Sunset</option>
      </select>
      {#if a.kind === 'clock'}
        <input aria-label="{label} time" type="time" value={toTime(a.time)} onchange={(e) => (draft[which] = { kind: 'clock', time: fromTime(e.currentTarget.value) })} />
      {:else}
        <input
          aria-label="{label} offset minutes"
          type="number"
          step="5"
          value={a.offsetMinutes}
          onchange={(e) => (draft[which] = { kind: a.kind, offsetMinutes: Number(e.currentTarget.value) })}
        />
      {/if}
    </span>
  </label>
{/snippet}

<form class="panel editor" onsubmit={save}>
  <label class="field wide">
    <span>Name</span>
    <input aria-label="Routine name" bind:value={draft.name} />
  </label>
  {@render anchor('start', 'Starts')}
  {@render anchor('end', 'Ends')}
  <label class="field">
    <span><input type="checkbox" aria-label="Fade from a fixed colour" bind:checked={fromEnabled} /> From</span>
    <input aria-label="From kelvin" type="number" min="1000" max="10000" step="100" disabled={!fromEnabled} value={draft.from ?? 6500} onchange={(e) => (draft.from = Number(e.currentTarget.value))} />
  </label>
  <label class="field">
    <span>To (K)</span>
    <input aria-label="To kelvin" type="number" min="1000" max="10000" step="100" bind:value={draft.to} />
  </label>
  <label class="field">
    <span>Fade (min)</span>
    <input aria-label="Fade minutes" type="number" min="1" max="240" bind:value={draft.fadeMinutes} />
  </label>
  <label class="field">
    <span>Icon</span>
    <select aria-label="Icon" bind:value={draft.icon}>
      <option value="sun">Sun</option>
      <option value="sunset">Sunset</option>
      <option value="candle">Candle</option>
      <option value="moon">Moon</option>
    </select>
  </label>
  <div class="buttons">
    {#if ondelete}<button type="button" class="btn danger" onclick={ondelete}>Delete</button>{/if}
    <span class="spacer"></span>
    <button type="button" class="btn" onclick={oncancel}>Cancel</button>
    <button type="submit" class="btn btn-primary">Save routine</button>
  </div>
</form>

<style>
  .editor {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px 12px;
    padding: 12px;
  }
  .field {
    display: flex;
    flex-direction: column;
    gap: 4px;
    font-size: 8.5px;
    font-weight: 600;
  }
  .wide {
    grid-column: 1 / -1;
  }
  .inline {
    display: flex;
    gap: 4px;
  }
  input:not([type='checkbox']),
  select {
    font: inherit;
    font-weight: 500;
    font-size: 9.5px;
    border: 1px solid var(--line);
    border-radius: 6px;
    padding: 4px 6px;
    background: #fff;
    min-width: 0;
    width: 100%;
  }
  input[type='checkbox'] {
    margin: 0 3px 0 0;
    vertical-align: -2px;
    accent-color: var(--rust);
  }
  .buttons {
    grid-column: 1 / -1;
    display: flex;
    gap: 6px;
  }
  .spacer {
    flex: 1;
  }
  .danger {
    color: var(--rust);
  }
</style>
