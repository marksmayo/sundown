/** Geometry for the 24-hour rhythm chart. Pure functions; no DOM. */

import { FILL_STOPS, kelvinColor, STROKE_STOPS } from './colors';
import type { ForecastPoint } from './types';

export interface Box {
  width: number;
  height: number;
  top: number;
  bottom: number;
}

export interface Point {
  x: number;
  y: number;
}

const DAY_MS = 24 * 3600 * 1000;
const mired = (k: number) => 1e6 / k;
const COOLEST = 6500;
const WARMEST = 1900;

/** Local midnight at or before `now`. */
export function dayStart(now: Date): Date {
  const d = new Date(now);
  d.setHours(0, 0, 0, 0);
  return d;
}

export const timeToX = (t: Date | string, start: Date, width: number) =>
  ((new Date(t).getTime() - start.getTime()) / DAY_MS) * width;

export function xToTime(x: number, start: Date, width: number): Date {
  const frac = Math.min(1, Math.max(0, x / width));
  return new Date(start.getTime() + frac * DAY_MS);
}

/** Cool colours sit high, warm low (mired scale reads naturally). */
export function kelvinToY(k: number, box: Box): number {
  const t = (mired(Math.min(COOLEST, Math.max(WARMEST, k))) - mired(COOLEST)) / (mired(WARMEST) - mired(COOLEST));
  return box.top + t * (box.height - box.top - box.bottom);
}

export function toPoints(forecast: ForecastPoint[], start: Date, box: Box): Point[] {
  return forecast.map((p) => ({ x: timeToX(p.at, start, box.width), y: kelvinToY(p.kelvin, box) }));
}

const r = (v: number) => Math.round(v * 10) / 10;

/** Smooth path through points (Catmull–Rom converted to cubic Béziers). */
export function smoothPath(points: Point[]): string {
  if (points.length === 0) return '';
  const p = points;
  let d = `M${r(p[0]!.x)},${r(p[0]!.y)}`;
  for (let i = 0; i < p.length - 1; i++) {
    const p0 = p[i - 1] ?? p[i]!;
    const p1 = p[i]!;
    const p2 = p[i + 1]!;
    const p3 = p[i + 2] ?? p2;
    const c1 = { x: p1.x + (p2.x - p0.x) / 6, y: p1.y + (p2.y - p0.y) / 6 };
    const c2 = { x: p2.x - (p3.x - p1.x) / 6, y: p2.y - (p3.y - p1.y) / 6 };
    d += ` C${r(c1.x)},${r(c1.y)} ${r(c2.x)},${r(c2.y)} ${r(p2.x)},${r(p2.y)}`;
  }
  return d;
}

/** The curve closed down to the baseline, for the shaded area. */
export function areaPath(points: Point[], baseline: number): string {
  if (points.length === 0) return '';
  const first = points[0]!;
  const last = points[points.length - 1]!;
  return `${smoothPath(points)} L${r(last.x)},${r(baseline)} L${r(first.x)},${r(baseline)} Z`;
}

export interface Stop {
  offset: number;
  color: string;
}

/** Horizontal gradient stops following the forecast's colour. */
export function gradientStops(forecast: ForecastPoint[], start: Date, fill = false, every = 3): Stop[] {
  const stops = fill ? FILL_STOPS : STROKE_STOPS;
  return forecast
    .filter((_, i) => i % every === 0 || i === forecast.length - 1)
    .map((p) => ({
      offset: Math.min(1, Math.max(0, timeToX(p.at, start, 1))),
      color: kelvinColor(p.kelvin, stops),
    }));
}

/** Kelvin at time `t`, linearly interpolated between forecast samples. */
export function kelvinAt(forecast: ForecastPoint[], t: Date): number {
  if (forecast.length === 0) return COOLEST;
  const ms = t.getTime();
  const times = forecast.map((p) => new Date(p.at).getTime());
  if (ms <= times[0]!) return forecast[0]!.kelvin;
  for (let i = 0; i < forecast.length - 1; i++) {
    if (ms <= times[i + 1]!) {
      const f = (ms - times[i]!) / (times[i + 1]! - times[i]! || 1);
      return forecast[i]!.kelvin + (forecast[i + 1]!.kelvin - forecast[i]!.kelvin) * f;
    }
  }
  return forecast[forecast.length - 1]!.kelvin;
}

/** X-axis labels at 12 AM, 6 AM, 12 PM, 6 PM and 11 PM. */
export function axisLabels(width: number): { x: number; label: string }[] {
  return [
    [0, '12 AM'],
    [6, '6 AM'],
    [12, '12 PM'],
    [18, '6 PM'],
    [23, '11 PM'],
  ].map(([h, label]) => ({ x: ((h as number) / 24) * width, label: label as string }));
}

/**
 * Display smoothing: a Gaussian blur over time (sigma in minutes). The
 * engine's schedule has short ramps; the rhythm chart shows the gentler
 * overall shape of the day, as in the design.
 */
export function smoothForecast(forecast: ForecastPoint[], sigmaMinutes = 50): ForecastPoint[] {
  if (sigmaMinutes <= 0 || forecast.length < 3) return forecast;
  const times = forecast.map((p) => new Date(p.at).getTime() / 60_000);
  const reach = sigmaMinutes * 3;
  return forecast.map((p, i) => {
    let sum = 0;
    let weight = 0;
    for (let j = 0; j < forecast.length; j++) {
      const d = times[j]! - times[i]!;
      if (Math.abs(d) > reach) continue;
      const w = Math.exp(-(d * d) / (2 * sigmaMinutes * sigmaMinutes));
      sum += w * forecast[j]!.kelvin;
      weight += w;
    }
    return { ...p, kelvin: sum / weight };
  });
}
