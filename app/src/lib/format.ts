import type { Alertness, Anchor, Coordinates, Routine } from './types';

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;

const plural = (n: number, unit: string) => `${n} ${unit}${n === 1 ? '' : 's'}`;

/** "4 hours ago", "in 25 minutes", "now". */
export function relative(target: string | Date, now: string | Date): string {
  const diff = new Date(target).getTime() - new Date(now).getTime();
  const abs = Math.abs(diff);
  if (abs < MINUTE) return 'now';
  const text = abs < HOUR ? plural(Math.round(abs / MINUTE), 'minute') : plural(Math.round(abs / HOUR), 'hour');
  return diff < 0 ? `${text} ago` : `in ${text}`;
}

function twelveHour(hours: number, minutes: number): string {
  const suffix = hours < 12 ? 'AM' : 'PM';
  const h = hours % 12 === 0 ? 12 : hours % 12;
  return `${h}:${String(minutes).padStart(2, '0')} ${suffix}`;
}

/** Local clock time of an instant, e.g. "6:44 AM". */
export function clockTime(at: string | Date): string {
  const d = new Date(at);
  return twelveHour(d.getHours(), d.getMinutes());
}

/** Minutes after midnight as "6:30 AM". */
export function wallTime(minutes: number): string {
  const m = ((Math.round(minutes) % 1440) + 1440) % 1440;
  return twelveHour(Math.floor(m / 60), m % 60);
}

/** "7h 42m" (minutes always two digits when hours shown). */
export function duration(minutes: number): string {
  const m = Math.max(0, Math.round(minutes));
  const h = Math.floor(m / 60);
  return h > 0 ? `${h}h ${String(m % 60).padStart(2, '0')}m` : `${m}m`;
}

/** "+18m", "−1h 05m", "±0m". */
export function delta(minutes: number): string {
  if (minutes === 0) return '±0m';
  return `${minutes > 0 ? '+' : '−'}${duration(Math.abs(minutes))}`;
}

export const kelvin = (k: number) => `${Math.round(k)}K`;

/** "34.0°N, 118.5°W". */
export function coords(c: Coordinates): string {
  const ns = c.latitude < 0 ? 'S' : 'N';
  const ew = c.longitude < 0 ? 'W' : 'E';
  return `${Math.abs(c.latitude).toFixed(1)}°${ns}, ${Math.abs(c.longitude).toFixed(1)}°${ew}`;
}

export function anchorLabel(a: Anchor): string {
  if (a.kind === 'clock') return wallTime(a.time);
  const name = a.kind === 'sunrise' ? 'Sunrise' : 'Sunset';
  if (a.offsetMinutes === 0) return name;
  return a.offsetMinutes > 0 ? `${name} + ${a.offsetMinutes}m` : `${name} − ${-a.offsetMinutes}m`;
}

/** "6:30 AM – 8:00 AM · 45m fade". */
export const routineWindow = (r: Routine) =>
  `${anchorLabel(r.start)} – ${anchorLabel(r.end)} · ${r.fadeMinutes}m fade`;

/** "3400K → 6500K" or "1900K". */
export const routineKelvin = (r: Routine) => (r.from === null ? kelvin(r.to) : `${kelvin(r.from)} → ${kelvin(r.to)}`);

const ALERTNESS: Record<Alertness, string> = {
  alert: 'Alert',
  readyToWork: 'Ready to Work',
  windingDown: 'Winding Down',
  readyForSleep: 'Ready for Sleep',
};

export const alertness = (a: Alertness) => ALERTNESS[a];

const WEEKDAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];

/** Weekday of a `YYYY-MM-DD` date, e.g. "Mon". */
export function weekday(date: string): string {
  const [y, m, d] = date.split('-').map(Number);
  return WEEKDAYS[new Date(Date.UTC(y!, m! - 1, d!)).getUTCDay()]!;
}

/** "Dec 7" for a `YYYY-MM-DD` date. */
export function shortDate(date: string): string {
  const [y, m, d] = date.split('-').map(Number);
  const month = new Date(Date.UTC(y!, m! - 1, d!)).toLocaleString('en-US', { month: 'short', timeZone: 'UTC' });
  return `${month} ${d}`;
}

/** Monday-first single letters. */
export const DAY_LETTERS = ['M', 'T', 'W', 'T', 'F', 'S', 'S'];
export const DAY_NAMES = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];

/** Transition speed label, matching `TransitionSpeed::label` in the core. */
export function speedLabel(seconds: number): string {
  if (seconds <= 0) return 'Instant';
  if (seconds < 20) return `Quick (${seconds}s)`;
  if (seconds < 300) return `Smooth (${seconds}s)`;
  return `Slow (${Math.floor(seconds / 60)}m)`;
}
