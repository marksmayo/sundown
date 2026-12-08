import type {
  ForecastPoint,
  Place,
  Preset,
  Routines,
  Settings,
  Snapshot,
  SolarWindow,
  Status,
  Trends,
} from './types';

/** Everything the UI can ask of the Sundown engine. */
export interface SundownApi {
  snapshot(): Promise<Snapshot>;
  onStatus(listener: (status: Status) => void): Promise<() => void>;
  forecast(): Promise<ForecastPoint[]>;
  trends(days: number): Promise<Trends>;
  setPreset(preset: Preset): Promise<void>;
  setKelvin(kelvin: number): Promise<void>;
  setWakeTime(minutes: number): Promise<void>;
  pause(minutes: number): Promise<void>;
  pauseUntilSunrise(): Promise<void>;
  resume(): Promise<void>;
  preview(at: string | null): Promise<void>;
  toggleDarkroom(): Promise<void>;
  saveSettings(settings: Settings): Promise<Settings>;
  updateRoutines(routines: Routines): Promise<void>;
  searchPlaces(query: string): Promise<Place[]>;
  autoDetect(): Promise<Place | null>;
  solarWindow(latitude: number, longitude: number): Promise<SolarWindow>;
  foregroundApp(): Promise<string | null>;
  expandColorRange(): Promise<void>;
}

/** Whether we are running inside the Tauri shell. */
export const inTauri = (w: object = globalThis) => '__TAURI_INTERNALS__' in w;
