/** Colour helpers for kelvin-tinted UI (curves, slider track, swatches). */

type Rgb = [number, number, number];

function parse(hex: string): Rgb {
  const n = parseInt(hex.replace('#', ''), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

function toHex([r, g, b]: Rgb): string {
  return `#${[r, g, b].map((v) => Math.round(v).toString(16).padStart(2, '0')).join('')}`;
}

/** Linear blend between two hex colours. */
export function mix(a: string, b: string, t: number): string {
  const k = Math.min(1, Math.max(0, t));
  const [ca, cb] = [parse(a), parse(b)];
  return toHex([0, 1, 2].map((i) => ca[i]! + (cb[i]! - ca[i]!) * k) as Rgb);
}

const mired = (k: number) => 1e6 / k;

/** UI colour stops, warm rust → soft neutral → daylight blue. */
export const STROKE_STOPS: [number, string][] = [
  [1900, '#c2502c'],
  [3400, '#d98a6a'],
  [4600, '#a7a0a0'],
  [6500, '#4b8db5'],
];

export const FILL_STOPS: [number, string][] = [
  [1900, '#f2cdbd'],
  [3400, '#f3dccf'],
  [4600, '#e6e4e3'],
  [6500, '#d3e4ee'],
];

/** Colour for a kelvin value along `stops`, interpolated in mired space. */
export function kelvinColor(k: number, stops: [number, string][] = STROKE_STOPS): string {
  const first = stops[0]!;
  const last = stops[stops.length - 1]!;
  if (k <= first[0]) return first[1];
  if (k >= last[0]) return last[1];
  for (let i = 0; i < stops.length - 1; i++) {
    const [k0, c0] = stops[i]!;
    const [k1, c1] = stops[i + 1]!;
    if (k >= k0 && k <= k1) {
      return mix(c0, c1, (mired(k0) - mired(k)) / (mired(k0) - mired(k1)));
    }
  }
  /* v8 ignore next */
  return last[1];
}
