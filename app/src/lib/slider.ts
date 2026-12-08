/**
 * Slider mappings. Both sliders are piecewise linear so the labelled middle
 * value sits exactly in the middle of the track, as in the design.
 */

export const KELVIN_MIN = 1900;
export const KELVIN_MID = 3400;
export const KELVIN_MAX = 6500;

const clamp01 = (v: number) => Math.min(1, Math.max(0, v));

/** Kelvin → 0..1 track position (1900 left, 3400 centre, 6500 right). */
export function kelvinToPos(k: number): number {
  if (k <= KELVIN_MID) return clamp01(((k - KELVIN_MIN) / (KELVIN_MID - KELVIN_MIN)) * 0.5);
  return clamp01(0.5 + ((k - KELVIN_MID) / (KELVIN_MAX - KELVIN_MID)) * 0.5);
}

/** Track position → kelvin, rounded to 50 K. */
export function posToKelvin(p: number): number {
  const t = clamp01(p);
  const k = t <= 0.5 ? KELVIN_MIN + (t / 0.5) * (KELVIN_MID - KELVIN_MIN) : KELVIN_MID + ((t - 0.5) / 0.5) * (KELVIN_MAX - KELVIN_MID);
  return Math.round(k / 50) * 50;
}

export const SPEED_MID = 60;
export const SPEED_MAX = 1800;

/** Transition seconds → position (instant left, 60 s centre, 30 min right). */
export function speedToPos(s: number): number {
  if (s <= SPEED_MID) return clamp01((s / SPEED_MID) * 0.5);
  return clamp01(0.5 + ((s - SPEED_MID) / (SPEED_MAX - SPEED_MID)) * 0.5);
}

/** Position → seconds: 5 s steps below a minute, whole minutes above. */
export function posToSpeed(p: number): number {
  const t = clamp01(p);
  if (t <= 0.5) return Math.round(((t / 0.5) * SPEED_MID) / 5) * 5;
  const s = SPEED_MID + ((t - 0.5) / 0.5) * (SPEED_MAX - SPEED_MID);
  return Math.round(s / 60) * 60;
}
