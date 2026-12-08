<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import MainView from './components/MainView.svelte';
  import SettingsView from './components/SettingsView.svelte';
  import type { AppState } from './lib/store.svelte';

  let { app }: { app: AppState } = $props();

  onMount(() => {
    app.init();
  });
  onDestroy(() => app.destroy());
</script>

<main class="app">
  {#if !app.status || !app.settings}
    <p class="loading" role="status">{app.error ?? 'Starting Sundown…'}</p>
  {:else if app.view === 'settings'}
    <SettingsView {app} initial={app.settings} />
  {:else}
    <MainView {app} />
  {/if}
</main>

<style>
  .app {
    max-width: 586px;
    margin: 0 auto;
    padding: 13px 0 28px;
  }
  @media (min-width: 900px) {
    .app {
      zoom: 1.3;
    }
  }
  @media (max-width: 620px) {
    .app {
      padding: 14px 12px 24px;
    }
  }
  .loading {
    text-align: center;
    color: var(--muted);
    font-size: 10px;
    margin-top: 80px;
  }
</style>
