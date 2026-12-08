<script lang="ts">
  import Icon from '../Icon.svelte';
  import { clockTime, coords } from '../../lib/format';
  import type { AppState } from '../../lib/store.svelte';
  import type { Place, Settings, SolarWindow } from '../../lib/types';

  let { app, draft = $bindable() }: { app: AppState; draft: Settings } = $props();

  const describe = (s: Settings) =>
    s.location ? (s.locationName ? `${s.locationName} (${coords(s.location)})` : coords(s.location)) : '';

  let text = $state(describe(draft));
  let results = $state<Place[]>([]);
  let solar = $state<SolarWindow | null>(null);
  let detecting = $state(false);
  let notFound = $state(false);
  let seq = 0;

  $effect(() => {
    const loc = draft.location;
    if (!loc) {
      solar = null;
      return;
    }
    const mine = ++seq;
    app.api.solarWindow(loc.latitude, loc.longitude).then(
      (w) => {
        if (mine === seq) solar = w;
      },
      () => {
        if (mine === seq) solar = null;
      },
    );
  });

  async function search(query: string) {
    text = query;
    notFound = false;
    results = query.trim().length >= 2 ? await app.api.searchPlaces(query).catch(() => []) : [];
  }

  function choose(p: Place) {
    draft.location = { latitude: p.latitude, longitude: p.longitude };
    draft.locationName = p.label === p.name ? null : p.name;
    text = describe(draft);
    results = [];
    notFound = false;
  }

  function submit(e: SubmitEvent) {
    e.preventDefault();
    if (results[0]) choose(results[0]);
    else notFound = text !== describe(draft);
  }

  async function detect() {
    detecting = true;
    const p = await app.api.autoDetect().catch(() => null);
    detecting = false;
    if (p) choose(p);
    else notFound = true;
  }
</script>

<section class="card">
  <h2 class="card-title">Location & solar sync</h2>
  <p class="card-sub">Calculates local sunrise, solar noon, and sunset</p>

  <form class="field" onsubmit={submit}>
    <label for="city" class="label">City or coordinates</label>
    <input
      id="city"
      autocomplete="off"
      role="combobox"
      aria-expanded={results.length > 0}
      aria-controls="city-results"
      value={text}
      oninput={(e) => search(e.currentTarget.value)}
      onkeydown={(e) => {
        if (e.key === 'Escape') results = [];
      }}
    />
    {#if results.length}
      <ul id="city-results" class="results" role="listbox">
        {#each results as p (p.name + p.label)}
          <li role="option" aria-selected="false">
            <button type="button" onclick={() => choose(p)}>
              <span>{p.name}</span><span class="mono">{p.label}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
    {#if notFound}<p class="error">Couldn't find that place. Try a nearby city or “34.0, -118.5”.</p>{/if}
  </form>

  <div class="panel window">
    <div>
      <p class="label">Today's solar window</p>
      <p class="mono times">
        {#if solar}
          Sunrise {solar.sunrise ? clockTime(solar.sunrise) : '—'} · Sunset {solar.sunset ? clockTime(solar.sunset) : '—'}
        {:else}
          Set a location to see sunrise and sunset
        {/if}
      </p>
    </div>
    <button type="button" class="btn detect" onclick={detect} disabled={detecting}>
      <Icon name="crosshair" size={10} />
      {detecting ? 'Detecting…' : 'Auto-detect'}
    </button>
  </div>
</section>

<style>
  .field {
    position: relative;
    margin-top: 28px;
  }
  .label {
    display: block;
    margin: 0;
    font-size: 8.5px;
    font-weight: 600;
  }
  input {
    margin-top: 5px;
    width: 100%;
    font: inherit;
    font-size: 10px;
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 7px;
    padding: 5px 9px;
  }
  .results {
    position: absolute;
    z-index: 2;
    left: 0;
    right: 0;
    margin: 4px 0 0;
    padding: 4px;
    list-style: none;
    background: var(--card);
    border: 1px solid var(--line);
    border-radius: 8px;
    box-shadow: 0 6px 18px rgb(80 40 20 / 0.12);
  }
  .results button {
    width: 100%;
    display: flex;
    justify-content: space-between;
    border: none;
    background: none;
    border-radius: 5px;
    padding: 5px 7px;
    font-size: 9.5px;
  }
  .results button:hover {
    background: var(--panel);
  }
  .results .mono {
    color: var(--muted);
    font-size: 8.5px;
  }
  .error {
    margin: 4px 0 0;
    font-size: 8px;
    color: var(--rust);
  }
  .window {
    margin-top: 10px;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    padding: 10px;
  }
  .times {
    margin: 4px 0 0;
    font-size: 7.5px;
    font-weight: 700;
  }
  .detect {
    flex: none;
    font-size: 8.5px;
    padding: 5px 9px;
  }
</style>
