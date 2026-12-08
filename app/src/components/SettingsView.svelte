<script lang="ts">
  import { untrack } from 'svelte';
  import Icon from './Icon.svelte';
  import WarningBanner from './WarningBanner.svelte';
  import DisplayCard from './settings/DisplayCard.svelte';
  import ExclusionsCard from './settings/ExclusionsCard.svelte';
  import LocationCard from './settings/LocationCard.svelte';
  import MoreCard from './settings/MoreCard.svelte';
  import type { AppState } from '../lib/store.svelte';
  import type { Settings } from '../lib/types';

  let { app, initial }: { app: AppState; initial: Settings } = $props();

  /** Edits stay local until "Save preferences"; Back discards them. */
  let draft = $state<Settings>(untrack(() => structuredClone($state.snapshot(initial)) as Settings));
  let saving = $state(false);

  async function save() {
    saving = true;
    const ok = await app.saveSettings($state.snapshot(draft) as Settings);
    saving = false;
    if (ok) app.view = 'main';
  }
</script>

<div class="view">
  <header class="header">
    <div class="title">
      <button type="button" class="icon-btn back" aria-label="Back" onclick={() => (app.view = 'main')}>
        <Icon name="back" size={12} />
      </button>
      <div>
        <h1>Settings & Integrations</h1>
        <p class="sub">Cross-platform display calibration, solar sync, and app exclusions.</p>
      </div>
    </div>
    <button type="button" class="btn btn-primary save" onclick={save} disabled={saving}>
      <Icon name="check" size={10} />
      {saving ? 'Saving…' : 'Save preferences'}
    </button>
  </header>

  <WarningBanner {app} />

  <div class="pair">
    <DisplayCard bind:draft />
    <LocationCard {app} bind:draft />
  </div>
  <ExclusionsCard {app} bind:draft />
  <MoreCard bind:draft />
</div>

<style>
  .view {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    padding: 7px 0 2px;
  }
  .title {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  .back {
    width: 24px;
    height: 24px;
  }
  h1 {
    margin: 0;
    font-size: 15px;
    font-weight: 700;
    letter-spacing: -0.01em;
  }
  .sub {
    margin: 3px 0 0;
    font-size: 9px;
    color: var(--ink-2);
  }
  .save {
    font-size: 9.5px;
    padding: 5px 9px;
  }
  .pair {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 14px;
  }
</style>
