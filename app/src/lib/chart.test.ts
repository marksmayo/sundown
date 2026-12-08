import { areaPath, axisLabels, dayStart, gradientStops, kelvinAt, kelvinToY, smoothForecast, smoothPath, timeToX, toPoints, xToTime, type Box } from './chart';
import { FILL_STOPS, kelvinColor, mix, STROKE_STOPS } from './colors';
import { kelvinToPos, posToKelvin, posToSpeed, speedToPos } from './slider';
import type { ForecastPoint } from './types';

const box: Box = { width: 240, height: 100, top: 20, bottom: 10 };
const start = new Date('2026-12-08T00:00:00Z');
const point = (hour: number, kelvin: number): ForecastPoint => ({
  at: new Date(start.getTime() + hour * 3600_000).toISOString(),
  kelvin,
  elevation: 0,
  period: 'day',
});

describe('chart geometry', () => {
  it('finds local midnight', () => {
    expect(dayStart(new Date('2026-12-08T10:30:00Z')).toISOString()).toBe('2026-12-08T00:00:00.000Z');
  });

  it('maps time to x and back, clamped to the day', () => {
    expect(timeToX(new Date('2026-12-08T12:00:00Z'), start, 240)).toBe(120);
    expect(xToTime(60, start, 240).toISOString()).toBe('2026-12-08T06:00:00.000Z');
    expect(xToTime(-10, start, 240)).toEqual(start);
    expect(xToTime(999, start, 240).getTime()).toBe(start.getTime() + 86_400_000);
  });

  it('puts cool colours at the top and warm at the bottom', () => {
    expect(kelvinToY(6500, box)).toBe(20);
    expect(kelvinToY(1900, box)).toBe(90);
    expect(kelvinToY(10000, box)).toBe(20);
    expect(kelvinToY(1000, box)).toBe(90);
    const mid = kelvinToY(3400, box);
    expect(mid).toBeGreaterThan(20);
    expect(mid).toBeLessThan(90);
  });

  it('builds smooth paths through the points', () => {
    expect(smoothPath([])).toBe('');
    expect(areaPath([], 100)).toBe('');
    const pts = toPoints([point(0, 1900), point(12, 6500), point(24, 1900)], start, box);
    expect(pts.map((p) => p.x)).toEqual([0, 120, 240]);
    const d = smoothPath(pts);
    expect(d.startsWith('M0,90')).toBe(true);
    expect(d.match(/C/g)).toHaveLength(2);
    expect(areaPath(pts, 100).endsWith('L240,100 L0,100 Z')).toBe(true);
  });

  it('colours the gradient along the forecast', () => {
    const forecast = [point(0, 1900), point(6, 3400), point(12, 6500), point(18, 3400)];
    const stops = gradientStops(forecast, start, false, 2);
    expect(stops.map((s) => s.offset)).toEqual([0, 0.5, 0.75]);
    expect(stops[0]!.color).toBe(STROKE_STOPS[0]![1]);
    expect(stops[1]!.color).toBe(STROKE_STOPS[3]![1]);
    expect(gradientStops(forecast, start, true)[0]!.color).toBe(FILL_STOPS[0]![1]);
  });

  it('interpolates kelvin between samples', () => {
    const forecast = [point(0, 2000), point(1, 4000)];
    expect(kelvinAt([], start)).toBe(6500);
    expect(kelvinAt(forecast, new Date(start.getTime() - 1))).toBe(2000);
    expect(kelvinAt(forecast, new Date(start.getTime() + 1800_000))).toBe(3000);
    expect(kelvinAt(forecast, new Date(start.getTime() + 7200_000))).toBe(4000);
  });

  it('smooths steps for display without moving plateaus', () => {
    const steps = Array.from({ length: 145 }, (_, i) => point(i / 6, i < 72 ? 1900 : 6500));
    const smooth = smoothForecast(steps);
    expect(smooth[0]!.kelvin).toBeCloseTo(1900);
    expect(smooth[144]!.kelvin).toBeCloseTo(6500);
    expect(smooth[72]!.kelvin).toBeGreaterThan(1900);
    expect(smooth[72]!.kelvin).toBeLessThan(6500);
    expect(smooth[71]!.kelvin).toBeLessThan(smooth[73]!.kelvin);
    expect(smoothForecast(steps, 0)).toBe(steps);
    expect(smoothForecast(steps.slice(0, 2))).toHaveLength(2);
  });

  it('labels the axis', () => {
    expect(axisLabels(240).map((l) => [l.x, l.label])).toEqual([
      [0, '12 AM'],
      [60, '6 AM'],
      [120, '12 PM'],
      [180, '6 PM'],
      [230, '11 PM'],
    ]);
  });
});

describe('colours', () => {
  it('mixes hex colours', () => {
    expect(mix('#000000', '#ffffff', 0.5)).toBe('#808080');
    expect(mix('#000000', '#ffffff', 2)).toBe('#ffffff');
  });

  it('interpolates kelvin colours in mired space', () => {
    expect(kelvinColor(1000)).toBe('#c2502c');
    expect(kelvinColor(9000)).toBe('#4b8db5');
    expect(kelvinColor(3400)).toBe('#d98a6a');
    expect(kelvinColor(5000)).not.toBe(kelvinColor(6000));
  });
});

describe('sliders', () => {
  it('centres 3400K on the kelvin slider', () => {
    expect(kelvinToPos(1900)).toBe(0);
    expect(kelvinToPos(3400)).toBe(0.5);
    expect(kelvinToPos(6500)).toBe(1);
    expect(kelvinToPos(9000)).toBe(1);
    expect(posToKelvin(0.5)).toBe(3400);
    expect(posToKelvin(1)).toBe(6500);
    expect(posToKelvin(0.25)).toBe(2650);
    expect(posToKelvin(-1)).toBe(1900);
  });

  it('centres 60 s on the speed slider', () => {
    expect(speedToPos(0)).toBe(0);
    expect(speedToPos(60)).toBe(0.5);
    expect(speedToPos(1800)).toBe(1);
    expect(posToSpeed(0.5)).toBe(60);
    expect(posToSpeed(0.25)).toBe(30);
    expect(posToSpeed(1)).toBe(1800);
    expect(posToSpeed(0.75) % 60).toBe(0);
  });
});
