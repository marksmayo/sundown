// Mirrors the serde shapes of sundown-core (camelCase).

export type Period = 'day' | 'sunrise' | 'sunset' | 'night' | 'goingToBed' | 'bedtime';
export type Preset = 'recommended' | 'studioFocus' | 'goldenSunset' | 'candlelight' | 'custom';
export type PlanSlot = 'day' | 'sunset' | 'bedtime';
export type Effect = 'none' | 'darkroom';
export type Alertness = 'alert' | 'readyToWork' | 'windingDown' | 'readyForSleep';

export interface ColorPlan {
  day: number;
  sunset: number;
  bedtime: number;
}

export interface Coordinates {
  latitude: number;
  longitude: number;
}

export interface SunTimes {
  previousSunrise: string | null;
  previousSunset: string | null;
  nextSunrise: string | null;
  nextSunset: string | null;
  elevation: number;
}

export interface Circadian {
  percent: number;
  alertness: Alertness;
}

export type DisableReason =
  | { kind: 'paused'; until: string }
  | { kind: 'untilSunrise'; until: string }
  | { kind: 'movieMode'; until: string }
  | { kind: 'fullscreen'; app: string }
  | { kind: 'app'; app: string };

export type Warning =
  | { kind: 'rangeLimited'; display: string; strength: number }
  | { kind: 'conflict'; display: string }
  | { kind: 'displayFailed'; display: string; error: unknown }
  | { kind: 'noDisplays' }
  | { kind: 'settingsRecovered' }
  | { kind: 'noChangeAtNight' }
  | { kind: 'locationEstimated' };

export interface Status {
  now: string;
  kelvin: number;
  targetKelvin: number;
  period: Period;
  periodLabel: string;
  kelvinName: string;
  routine: string | null;
  preview: string | null;
  transitionLabel: string;
  transitionStyle: string;
  slot: PlanSlot;
  plan: ColorPlan;
  preset: Preset;
  brightness: number;
  effect: Effect;
  headline: string;
  sun: SunTimes;
  nextWake: string;
  previousWake: string;
  bedtimeStart: string;
  wakeTime: number;
  wakeTimeLabel: string;
  circadian: Circadian;
  disabled: DisableReason[];
  warnings: Warning[];
  location: Coordinates;
  locationLabel: string;
  locationName: string | null;
  locationIsEstimate: boolean;
  todaySunrise: string | null;
  todaySunset: string | null;
  swatch: string;
}

export interface ForecastPoint {
  at: string;
  kelvin: number;
  elevation: number;
  period: Period;
}

export type Anchor =
  | { kind: 'clock'; time: number }
  | { kind: 'sunrise'; offsetMinutes: number }
  | { kind: 'sunset'; offsetMinutes: number };

export type RoutineIcon = 'sun' | 'sunset' | 'candle' | 'moon';

export interface Routine {
  id: string;
  name: string;
  icon: RoutineIcon;
  start: Anchor;
  end: Anchor;
  from: number | null;
  to: number;
  fadeMinutes: number;
  enabled: boolean;
}

export interface Routines {
  days: boolean[];
  items: Routine[];
}

export interface Settings {
  version: number;
  location: Coordinates | null;
  locationName: string | null;
  wakeTime: number;
  preset: Preset;
  customPlan: ColorPlan;
  bedtimeMode: boolean;
  sleepHours: number;
  transitionSpeed: number;
  brightness: number;
  effect: Effect;
  disableFullscreen: boolean;
  disabledApps: string[];
  hotkeys: { enabled: boolean; bindings: Record<string, string> };
  startMinimized: boolean;
  launchAtLogin: boolean;
  darkModeAtSunset: boolean;
  backwardsAlarm: boolean;
  watchdog: boolean;
  matchCursorWarmth: boolean;
  sleepInsights: boolean;
  routines: Routines;
}

export type NightQuality = 'good' | 'short' | 'noData';

export interface NightSummary {
  night: string;
  sleepMinutes: number | null;
  avgKelvin: number | null;
  shieldPercent: number | null;
  quality: NightQuality;
}

export interface Trends {
  days: number;
  nights: NightSummary[];
  avgSleepMinutes: number | null;
  sleepDeltaMinutes: number | null;
  shieldPercent: number | null;
  warmBy: number | null;
  streakNights: number;
}

export interface PresetTile {
  id: Preset;
  label: string;
  summary: string;
  tagline: string;
}

export interface Place {
  name: string;
  latitude: number;
  longitude: number;
  label: string;
}

export interface SolarWindow {
  sunrise: string | null;
  sunset: string | null;
}

export interface Snapshot {
  status: Status;
  settings: Settings;
  forecast: ForecastPoint[];
  presets: PresetTile[];
}
