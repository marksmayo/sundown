import '@fontsource-variable/figtree';
import '@fontsource-variable/jetbrains-mono';
import './app.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { inTauri } from './lib/api';
import { AppState } from './lib/store.svelte';

async function start() {
  const api = inTauri() ? (await import('./lib/tauri-api')).tauriApi : new (await import('./lib/mock-api')).MockApi();
  const app = new AppState(api);
  if (location.hash === '#settings') app.view = 'settings';
  mount(App, { target: document.getElementById('app')!, props: { app } });
}

start();
