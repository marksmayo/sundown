import { MockApi, type MockOptions } from '../lib/mock-api';
import { AppState } from '../lib/store.svelte';

export const NOW = new Date('2026-12-08T10:30:00Z');

/** A loaded `AppState` over a fresh `MockApi` fixed at 10:30 AM UTC. */
export async function rig(options: MockOptions = {}) {
  const api = new MockApi({ now: NOW, ...options });
  const app = new AppState(api);
  await app.init();
  return { api, app };
}

/** Lets pending promises (and the store reloads they trigger) settle. */
export const settle = () => new Promise((r) => setTimeout(r, 0));
