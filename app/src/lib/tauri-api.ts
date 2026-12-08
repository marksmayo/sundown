import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { SundownApi } from './api';
import type { Status } from './types';

/** The engine behind Tauri commands (see app/src-tauri/src/commands.rs). */
export const tauriApi: SundownApi = {
  snapshot: () => invoke('snapshot'),
  onStatus: (listener) => listen<Status>('status', (e) => listener(e.payload)),
  forecast: () => invoke('forecast'),
  trends: (days) => invoke('trends', { days }),
  setPreset: (preset) => invoke('set_preset', { preset }),
  setKelvin: (kelvin) => invoke('set_kelvin', { kelvin }),
  setWakeTime: (minutes) => invoke('set_wake_time', { minutes }),
  pause: (minutes) => invoke('pause', { minutes }),
  pauseUntilSunrise: () => invoke('pause_until_sunrise'),
  resume: () => invoke('resume'),
  preview: (at) => invoke('preview', { at }),
  toggleDarkroom: () => invoke('toggle_darkroom'),
  saveSettings: (settings) => invoke('save_settings', { settings }),
  updateRoutines: (routines) => invoke('update_routines', { routines }),
  searchPlaces: (query) => invoke('search_places', { query }),
  autoDetect: () => invoke('auto_detect'),
  solarWindow: (latitude, longitude) => invoke('solar_window', { latitude, longitude }),
  foregroundApp: () => invoke('foreground_app'),
  expandColorRange: () => invoke('expand_color_range'),
};
