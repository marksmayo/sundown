<script lang="ts">
  import Icon from '../Icon.svelte';
  import type { AppState } from '../../lib/store.svelte';
  import type { Settings } from '../../lib/types';

  let { app, draft = $bindable() }: { app: AppState; draft: Settings } = $props();

  let foreground = $state<string | null>(null);
  let typing = $state(false);
  let name = $state('');

  const key = (s: string) => s.trim().toLowerCase().replace(/\.exe$/, '');
  const has = (s: string) => draft.disabledApps.some((a) => key(a) === key(s));
  const suggestion = $derived(foreground && !has(foreground) ? foreground : null);

  $effect(() => {
    app.api.foregroundApp().then(
      (f) => (foreground = f),
      () => (foreground = null),
    );
  });

  function add(label: string) {
    const clean = label.trim();
    if (clean && !has(clean)) draft.disabledApps = [...draft.disabledApps, clean];
  }

  function submit(e: SubmitEvent) {
    e.preventDefault();
    add(name);
    name = '';
    typing = false;
  }
</script>

<section class="card">
  <h2 class="card-title">Color-accurate app exclusions</h2>
  <p class="card-sub">Automatically pause warmth while these apps are focused</p>

  <div class="chips">
    {#each draft.disabledApps as a (a)}
      <span class="chip app">
        {a}
        <button type="button" aria-label="Remove {a}" onclick={() => (draft.disabledApps = draft.disabledApps.filter((x) => x !== a))}>
          <Icon name="close" size={7} />
        </button>
      </span>
    {/each}
    {#if suggestion}
      <button type="button" class="chip add" onclick={() => add(suggestion)}><Icon name="plus" size={8} /> Add {suggestion}</button>
    {/if}
    {#if typing}
      <form onsubmit={submit}>
        <!-- svelte-ignore a11y_autofocus -->
        <input
          class="chip"
          aria-label="App name"
          placeholder="App name"
          bind:value={name}
          autofocus
          onblur={() => {
            if (!name) typing = false;
          }}
        />
      </form>
    {:else}
      <button type="button" class="chip add other" onclick={() => (typing = true)}>
        <Icon name="plus" size={8} />
        {suggestion ? 'Other app' : 'Add app'}
      </button>
    {/if}
  </div>
</section>

<style>
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 14px;
  }
  .app {
    background: var(--panel);
    font-size: 8.5px;
    font-weight: 700;
    padding: 3px 6px 3px 9px;
  }
  .app button {
    border: none;
    background: none;
    padding: 2px;
    display: grid;
    place-items: center;
    color: var(--ink-2);
    border-radius: 50%;
  }
  .add {
    font-size: 8.5px;
    font-weight: 700;
    padding: 3px 10px;
  }
  .other {
    border-style: dashed;
    color: var(--ink-2);
  }
  input.chip {
    font: inherit;
    font-size: 8.5px;
    width: 110px;
  }
</style>
