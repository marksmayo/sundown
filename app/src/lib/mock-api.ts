/**
 * An in-memory stand-in for the engine. Used when the UI runs in a plain
 * browser (design previews, screenshots) and by component tests. The data
 * mirrors a typical Los Angeles weekday at 10:30 AM.
 */

import type { SundownApi } from './api';
import { kelvinAt } from './chart';
import type {
  ForecastPoint,
  Period,
  Place,
  Preset,
  PresetTile,
  Routines,
  Settings,
  Snapshot,
  SolarWindow,
  Status,
  Trends,
} from './types';

export const PRESETS: PresetTile[] = [
  { id: 'recommended', label: 'Recommended', summary: '6500K → 3400K', tagline: 'Warm at sunset, with a candle before bed' },
  { id: 'studioFocus', label: 'Studio Focus', summary: '5500K', tagline: 'Gentle warmth that keeps colours true' },
  { id: 'goldenSunset', label: 'Golden Sunset', summary: '3400K', tagline: 'One golden colour from dusk to dawn' },
  { id: 'candlelight', label: 'Candlelight', summary: '1900K', tagline: 'Firelight evenings for deep wind-down' },
];

const PLANS: Record<Exclude<Preset, 'custom'>, [number, number, number]> = {
  recommended: [6500, 3400, 2300],
  studioFocus: [6500, 5500, 5500],
  goldenSunset: [6500, 3400, 3400],
  candlelight: [6500, 1900, 1900],
};

export const DEFAULT_ROUTINES: Routines = {
  days: [true, true, true, true, true, true, true],
  items: [
    { id: 'morning', name: 'Morning Daylight Ramp', icon: 'sun', start: { kind: 'clock', time: 390 }, end: { kind: 'clock', time: 480 }, from: 3400, to: 6500, fadeMinutes: 45, enabled: true },
    { id: 'golden-hour', name: 'Golden Hour Wind-Down', icon: 'sunset', start: { kind: 'sunset', offsetMinutes: 0 }, end: { kind: 'clock', time: 1290 }, from: 6500, to: 3400, fadeMinutes: 60, enabled: true },
    { id: 'deep-night', name: 'Deep Night Candlelight', icon: 'candle', start: { kind: 'clock', time: 1290 }, end: { kind: 'clock', time: 390 }, from: null, to: 1900, fadeMinutes: 30, enabled: true },
  ],
};

const PLACES: Place[] = [
  { name: 'Los Angeles, CA', latitude: 34.0, longitude: -118.5, label: '34.0°N, 118.5°W' },
  { name: 'London, UK', latitude: 51.5, longitude: -0.1, label: '51.5°N, 0.1°W' },
  { name: 'Sydney, NSW', latitude: -33.9, longitude: 151.2, label: '33.9°S, 151.2°E' },
  { name: 'New York, NY', latitude: 40.7, longitude: -74.0, label: '40.7°N, 74.0°W' },
];

/** Hour-of-day keyframes (hours, kelvin) for the demo day. */
const KEYS: [number, number][] = [
  [0, 1900], [1, 1900], [7, 6500], [15, 6500], [22.5, 1900], [24, 1900],
];

const smooth = (t: number) => t * t * (3 - 2 * t);

export function demoKelvin(hour: number): number {
  for (let i = 0; i < KEYS.length - 1; i++) {
    const [h0, k0] = KEYS[i]!;
    const [h1, k1] = KEYS[i + 1]!;
    if (hour >= h0 && hour <= h1) return k0 + (k1 - k0) * smooth((hour - h0) / (h1 - h0));
  }
  return KEYS[KEYS.length - 1]![1];
}

function periodAt(hour: number): Period {
  if (hour >= 21.5 || hour < 6.5) return 'bedtime';
  if (hour >= 17) return 'night';
  if (hour >= 16) return 'sunset';
  return hour < 7.25 ? 'sunrise' : 'day';
}

const PERIOD_LABEL: Record<Period, string> = {
  day: 'Daylight', sunrise: 'Sunrise', sunset: 'Sunset', night: 'Evening', goingToBed: 'Wind-down', bedtime: 'Bedtime',
};

function kelvinName(k: number): string {
  if (k >= 6000) return 'Crisp Daylight';
  if (k >= 5000) return 'Sunlight';
  if (k >= 4000) return 'Soft White';
  if (k >= 3000) return 'Sunset';
  if (k >= 2400) return 'Incandescent';
  if (k >= 1700) return 'Candle';
  return 'Ember';
}

function transitionLabel(s: number): [string, string] {
  if (s === 0) return ['Instant', 'Instant switch'];
  if (s < 20) return [`Quick (${s}s)`, 'Quick fade'];
  if (s < 300) return [`Smooth (${s}s)`, 'Smooth glide'];
  return [`Slow (${Math.floor(s / 60)}m)`, 'Slow sunset'];
}

export function defaultSettings(): Settings {
  return {
    version: 1,
    location: { latitude: 34.0, longitude: -118.5 },
    locationName: 'Los Angeles, CA',
    wakeTime: 390,
    preset: 'recommended',
    customPlan: { day: 6500, sunset: 3400, bedtime: 2300 },
    bedtimeMode: true,
    sleepHours: 9,
    transitionSpeed: 60,
    brightness: 1,
    effect: 'none',
    disableFullscreen: false,
    disabledApps: ['Figma', 'DaVinci Resolve', 'Lightroom Classic'],
    hotkeys: { enabled: true, bindings: {} },
    startMinimized: true,
    launchAtLogin: true,
    darkModeAtSunset: false,
    backwardsAlarm: true,
    watchdog: true,
    matchCursorWarmth: false,
    sleepInsights: true,
    routines: structuredClone(DEFAULT_ROUTINES),
  };
}

/** Local time today at `hours` (fractional). */
function today(base: Date, hours: number): Date {
  const d = new Date(base);
  d.setHours(0, 0, 0, 0);
  return new Date(d.getTime() + hours * 3600_000);
}

const WEEK_MINUTES = [455, 478, 364, 490, 482, 480, 485];
const WEEK_KELVIN = [2400, 2350, 3100, 2300, 2350, 2400, 2300];

export function demoTrends(days: number): Trends {
  const end = Date.UTC(2026, 11, 6); // a Sunday
  const nights = Array.from({ length: days }, (_, i) => {
    const idx = days - 1 - i;
    const date = new Date(end - idx * 86_400_000).toISOString().slice(0, 10);
    const w = (7 - 1 - (idx % 7)) % 7;
    const minutes = WEEK_MINUTES[w]! - (idx >= 7 ? (idx * 7) % 23 : 0);
    return {
      night: date,
      sleepMinutes: minutes,
      avgKelvin: WEEK_KELVIN[w]!,
      shieldPercent: minutes < 420 ? 71 : 97,
      quality: (minutes >= 420 ? 'good' : 'short') as 'good' | 'short',
    };
  });
  return {
    days,
    nights,
    avgSleepMinutes: days === 7 ? 462 : 455,
    sleepDeltaMinutes: days === 7 ? 18 : 6,
    shieldPercent: 94,
    warmBy: 1230,
    streakNights: 12,
  };
}

export interface MockOptions {
  /** Fixed "now"; defaults to today at 10:30 AM local time. */
  now?: Date;
  foreground?: string | null;
}

export class MockApi implements SundownApi {
  settings: Settings = defaultSettings();
  paused = false;
  previewAt: string | null = null;
  darkroom = false;
  readonly now: Date;
  foregroundName: string | null;
  private listeners = new Set<(s: Status) => void>();
  calls: string[] = [];

  constructor(options: MockOptions = {}) {
    this.now = options.now ?? today(new Date(), 10.5);
    this.foregroundName = options.foreground === undefined ? 'Blender' : options.foreground;
  }

  private hour(at: Date): number {
    return (at.getTime() - today(at, 0).getTime()) / 3600_000;
  }

  forecastSync(): ForecastPoint[] {
    return Array.from({ length: 145 }, (_, i) => {
      const at = today(this.now, i / 6);
      const hour = i / 6;
      return { at: at.toISOString(), kelvin: demoKelvin(hour), elevation: 0, period: periodAt(hour) };
    });
  }

  status(): Status {
    const now = this.now;
    const hour = this.hour(now);
    const forecast = this.forecastSync();
    const shown = this.previewAt ? kelvinAt(forecast, new Date(this.previewAt)) : this.paused ? 6500 : demoKelvin(hour);
    const k = Math.round(shown);
    const [label, style] = transitionLabel(this.settings.transitionSpeed);
    const plan = this.settings.preset === 'custom' ? this.settings.customPlan : (([d, s, b]) => ({ day: d, sunset: s, bedtime: b }))(PLANS[this.settings.preset]);
    const period = periodAt(hour);
    const wake = this.settings.wakeTime / 60;
    const loc = this.settings.location ?? { latitude: 34, longitude: -118.5 };
    return {
      now: now.toISOString(),
      kelvin: k,
      targetKelvin: k,
      period,
      periodLabel: this.paused ? 'Paused' : PERIOD_LABEL[period],
      kelvinName: kelvinName(k),
      routine: null,
      preview: this.previewAt,
      transitionLabel: label,
      transitionStyle: style,
      slot: period === 'day' || period === 'sunrise' ? 'day' : period === 'bedtime' ? 'bedtime' : 'sunset',
      plan,
      preset: this.settings.preset,
      brightness: 1,
      effect: this.darkroom ? 'darkroom' : 'none',
      headline: this.paused ? 'Disabled for now.' : 'The sun is up. Light is making your body earlier.',
      sun: {
        previousSunrise: today(now, 6.5).toISOString(),
        previousSunset: today(now, -7.25).toISOString(),
        nextSunrise: today(now, 30.5).toISOString(),
        nextSunset: today(now, 16.73).toISOString(),
        elevation: 32,
      },
      nextWake: today(now, wake + 24).toISOString(),
      previousWake: today(now, wake).toISOString(),
      bedtimeStart: today(now, wake + 15).toISOString(),
      wakeTime: this.settings.wakeTime,
      wakeTimeLabel: '',
      circadian: { percent: 65, alertness: 'readyToWork' },
      disabled: this.paused ? [{ kind: 'paused', until: today(now, hour + 1).toISOString() }] : [],
      warnings: [],
      location: loc,
      locationLabel: '',
      locationName: this.settings.locationName,
      locationIsEstimate: this.settings.location === null,
      todaySunrise: today(now, 6.73).toISOString(),
      todaySunset: today(now, 16.73).toISOString(),
      swatch: '#ffffff',
    };
  }

  private emit() {
    const s = this.status();
    this.listeners.forEach((l) => l(s));
  }

  private record(name: string) {
    this.calls.push(name);
    this.emit();
  }

  async snapshot(): Promise<Snapshot> {
    return { status: this.status(), settings: structuredClone(this.settings), forecast: this.forecastSync(), presets: PRESETS };
  }

  async onStatus(listener: (s: Status) => void) {
    this.listeners.add(listener);
    return () => void this.listeners.delete(listener);
  }

  async forecast() {
    return this.forecastSync();
  }

  async trends(days: number) {
    return demoTrends(days);
  }

  async setPreset(preset: Preset) {
    this.settings.preset = preset;
    this.record(`setPreset:${preset}`);
  }

  async setKelvin(k: number) {
    this.settings.preset = 'custom';
    this.settings.customPlan = { ...this.settings.customPlan, day: k };
    this.record(`setKelvin:${k}`);
  }

  async setWakeTime(minutes: number) {
    this.settings.wakeTime = minutes;
    this.record(`setWakeTime:${minutes}`);
  }

  async pause(minutes: number) {
    this.paused = true;
    this.record(`pause:${minutes}`);
  }

  async pauseUntilSunrise() {
    this.paused = true;
    this.record('pauseUntilSunrise');
  }

  async resume() {
    this.paused = false;
    this.record('resume');
  }

  async preview(at: string | null) {
    this.previewAt = at;
    this.record(`preview:${at === null ? 'off' : 'on'}`);
  }

  async toggleDarkroom() {
    this.darkroom = !this.darkroom;
    this.record('toggleDarkroom');
  }

  async saveSettings(settings: Settings) {
    this.settings = structuredClone(settings);
    this.record('saveSettings');
    return structuredClone(this.settings);
  }

  async updateRoutines(routines: Routines) {
    this.settings.routines = structuredClone(routines);
    this.record('updateRoutines');
  }

  async searchPlaces(query: string) {
    const q = query.trim().toLowerCase();
    const m = q.match(/^(-?\d+(?:\.\d+)?)\s*,\s*(-?\d+(?:\.\d+)?)$/);
    if (m) {
      const [lat, lon] = [Number(m[1]), Number(m[2])];
      const label = `${Math.abs(lat).toFixed(1)}°${lat < 0 ? 'S' : 'N'}, ${Math.abs(lon).toFixed(1)}°${lon < 0 ? 'W' : 'E'}`;
      return Math.abs(lat) <= 90 && Math.abs(lon) <= 180 ? [{ name: label, latitude: lat, longitude: lon, label }] : [];
    }
    return q ? PLACES.filter((p) => p.name.toLowerCase().includes(q)) : [];
  }

  async autoDetect(): Promise<Place | null> {
    return PLACES[0]!;
  }

  async solarWindow(): Promise<SolarWindow> {
    return { sunrise: today(this.now, 6.73).toISOString(), sunset: today(this.now, 16.73).toISOString() };
  }

  async foregroundApp() {
    return this.foregroundName;
  }

  async expandColorRange() {
    this.record('expandColorRange');
  }
}
