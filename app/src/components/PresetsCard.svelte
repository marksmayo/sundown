<script lang="ts">
  import type { AppState } from '../lib/store.svelte';

  let { app }: { app: AppState } = $props();
  const active = $derived(app.status?.preset ?? app.settings?.preset);
</script>

<section class="card">
  <div class="head">
    <h2 class="card-title">Lighting presets</h2>
    <span class="style">{app.status?.transitionStyle ?? ''}</span>
  </div>
  <div class="grid">
    {#each app.presets as p (p.id)}
      <button
        type="button"
        class="tile"
        class:selected={active === p.id}
        aria-pressed={active === p.id}
        title={p.tagline}
        onclick={() => app.setPreset(p.id)}
      >
        <span class="name">{p.label}</span>
        <span class="summary mono">{p.summary}</span>
      </button>
    {/each}
  </div>
  {#if active === 'custom'}<p class="custom">Custom colours in use. Pick a preset to reset.</p>{/if}
</section>

<style>
  .head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    margin-bottom: 12px;
  }
  .style {
    font-size: 8.5px;
    color: var(--ink-2);
  }
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 6px;
  }
  .tile {
    text-align: left;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    padding: 9px 9px 10px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-height: 44px;
    transition: background 120ms;
  }
  .tile:hover {
    background: #fbefe9;
  }
  .tile.selected {
    background: var(--rust);
    border-color: var(--rust);
    color: #fff;
  }
  .name {
    font-size: 9.5px;
    font-weight: 700;
  }
  .summary {
    font-size: 8px;
    font-weight: 600;
  }
  .custom {
    margin: 8px 0 0;
    font-size: 8px;
    color: var(--muted);
  }
</style>
