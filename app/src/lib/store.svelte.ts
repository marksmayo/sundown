import type { SundownApi } from './api';
import type { ForecastPoint, Preset, PresetTile, Routines, Settings, Status, Trends } from './types';

export type View = 'main' | 'settings';

/** UI state shared by every component; talks to the engine via `SundownApi`. */
export class AppState {
  status = $state<Status | null>(null);
  settings = $state<Settings | null>(null);
  forecast = $state<ForecastPoint[]>([]);
  presets = $state<PresetTile[]>([]);
  trends = $state<Trends | null>(null);
  trendDays = $state(7);
  view = $state<View>('main');
  error = $state<string | null>(null);
  private unlisten: (() => void) | null = null;

  constructor(readonly api: SundownApi) {}

  /** Runs an engine call, surfacing failures instead of throwing. */
  private async run<T>(work: () => Promise<T>): Promise<T | undefined> {
    try {
      this.error = null;
      return await work();
    } catch (e) {
      this.error = e instanceof Error ? e.message : String(e);
      return undefined;
    }
  }

  async init() {
    await this.reload();
    await this.run(async () => {
      this.trends = await this.api.trends(this.trendDays);
      this.unlisten = await this.api.onStatus((s) => (this.status = s));
    });
  }

  destroy() {
    this.unlisten?.();
    this.unlisten = null;
  }

  /** Re-reads status, settings and the forecast. */
  async reload() {
    await this.run(async () => {
      const snap = await this.api.snapshot();
      this.status = snap.status;
      this.settings = snap.settings;
      this.forecast = snap.forecast;
      this.presets = snap.presets;
    });
  }

  async setTrendDays(days: number) {
    this.trendDays = days;
    await this.run(async () => (this.trends = await this.api.trends(days)));
  }

  async setPreset(preset: Preset) {
    await this.run(() => this.api.setPreset(preset));
    await this.reload();
  }

  async setKelvin(kelvin: number) {
    await this.run(() => this.api.setKelvin(kelvin));
    await this.reload();
  }

  async stepWake(minutes: number) {
    const current = this.settings?.wakeTime ?? 420;
    const next = (((current + minutes) % 1440) + 1440) % 1440;
    await this.run(() => this.api.setWakeTime(next));
    await this.reload();
  }

  get paused(): boolean {
    return (this.status?.disabled ?? []).some((d) => d.kind === 'paused' || d.kind === 'untilSunrise');
  }

  async togglePause() {
    await this.run(() => (this.paused ? this.api.resume() : this.api.pause(60)));
    await this.reload();
  }

  async preview(at: Date | null) {
    await this.run(() => this.api.preview(at ? at.toISOString() : null));
  }

  async toggleDarkroom() {
    await this.run(() => this.api.toggleDarkroom());
    await this.reload();
  }

  async updateRoutines(routines: Routines) {
    await this.run(() => this.api.updateRoutines($state.snapshot(routines) as Routines));
    await this.reload();
  }

  async saveSettings(settings: Settings) {
    const saved = await this.run(() => this.api.saveSettings($state.snapshot(settings) as Settings));
    if (saved) {
      this.settings = saved;
      await this.reload();
    }
    return saved !== undefined;
  }

  async expandColorRange() {
    await this.run(() => this.api.expandColorRange());
  }
}
