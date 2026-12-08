<script lang="ts">
  import Icon from './Icon.svelte';
  import type { AppState } from '../lib/store.svelte';
  import type { Warning } from '../lib/types';

  let { app }: { app: AppState } = $props();

  const MESSAGES: Partial<Record<Warning['kind'], string>> = {
    rangeLimited: 'Your system limits how warm colours can go.',
    conflict: 'Another app keeps changing screen colours (for example Night Light). Turn it off to avoid flicker.',
    displayFailed: "A display couldn't be adjusted.",
    noDisplays: 'No adjustable displays were found.',
    settingsRecovered: 'Your settings file was damaged, so defaults are in use. A backup was kept.',
    noChangeAtNight: "Your evening colours are set to daylight, so the screen won't change.",
  };

  const shown = $derived.by(() => {
    const seen = new Set<string>();
    return (app.status?.warnings ?? []).filter((w) => MESSAGES[w.kind] && !seen.has(w.kind) && seen.add(w.kind));
  });
</script>

{#each shown as w (w.kind)}
  <div class="banner" role="status">
    <Icon name="warning" size={12} stroke="var(--rust-2)" />
    <span>{MESSAGES[w.kind]}</span>
    {#if w.kind === 'rangeLimited'}
      <button type="button" class="btn" onclick={() => app.expandColorRange()}>Expand colour range</button>
    {/if}
  </div>
{/each}
{#if app.error}
  <div class="banner" role="alert"><Icon name="warning" size={12} stroke="var(--rust-2)" /><span>{app.error}</span></div>
{/if}

<style>
  .banner {
    display: flex;
    align-items: center;
    gap: 8px;
    background: #fff4ef;
    border: 1px solid var(--line);
    border-radius: var(--radius-sm);
    padding: 7px 10px;
    font-size: 9.5px;
    color: var(--ink-2);
  }
  .banner span {
    flex: 1;
  }
</style>
