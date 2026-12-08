<script lang="ts">
  import Icon from './Icon.svelte';
  import type { AppState } from '../lib/store.svelte';

  let { app }: { app: AppState } = $props();
  const status = $derived(app.status);
</script>

<header class="header">
  <div class="brand">
    <div class="logo"><Icon name="logo" size={14} stroke="var(--rust)" /></div>
    <div>
      <div class="title-row">
        <h1>Sundown</h1>
        {#if status}<span class="badge" class:paused={app.paused}>{status.periodLabel}</span>{/if}
      </div>
      <p class="headline">{status?.headline ?? ''}</p>
    </div>
  </div>
  <div class="actions">
    <button type="button" class="btn" onclick={() => app.togglePause()}>
      <Icon name={app.paused ? 'play' : 'pause'} size={12} stroke="var(--rust-2)" />
      {app.paused ? 'Resume' : 'Pause 1h'}
    </button>
    <button type="button" class="icon-btn" aria-label="Settings" onclick={() => (app.view = 'settings')}>
      <Icon name="sliders" size={13} />
    </button>
  </div>
</header>

<style>
  .header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    padding: 4px 0 2px;
  }
  .brand {
    display: flex;
    gap: 10px;
    align-items: flex-start;
  }
  .logo {
    width: 28px;
    height: 28px;
    border-radius: 7px;
    border: 1px solid var(--line);
    background: var(--card);
    display: grid;
    place-items: center;
  }
  .title-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  h1 {
    margin: 0;
    font-size: 15px;
    font-weight: 700;
    letter-spacing: -0.01em;
  }
  .badge {
    background: var(--mint);
    color: var(--mint-ink);
    border-radius: 999px;
    padding: 1px 6px;
    font-size: 8px;
    font-weight: 600;
  }
  .badge.paused {
    background: var(--rust-soft);
    color: var(--rust);
  }
  .headline {
    margin: 2px 0 0;
    font-size: 9.5px;
    color: var(--ink-2);
  }
  .actions {
    display: flex;
    gap: 6px;
  }
  .actions .btn {
    padding: 3px 10px;
  }
  .actions .icon-btn {
    width: 23px;
    height: 23px;
  }
</style>
