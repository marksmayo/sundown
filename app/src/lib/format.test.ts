import {
  alertness,
  anchorLabel,
  clockTime,
  coords,
  delta,
  duration,
  kelvin,
  relative,
  routineKelvin,
  routineWindow,
  shortDate,
  speedLabel,
  wallTime,
  weekday,
} from './format';
import { DEFAULT_ROUTINES } from './mock-api';

describe('relative', () => {
  const now = '2026-12-08T10:30:00Z';
  it.each([
    ['2026-12-08T10:30:20Z', 'now'],
    ['2026-12-08T06:30:00Z', '4 hours ago'],
    ['2026-12-08T09:30:00Z', '1 hour ago'],
    ['2026-12-08T10:55:00Z', 'in 25 minutes'],
    ['2026-12-08T10:31:00Z', 'in 1 minute'],
    ['2026-12-08T13:30:00Z', 'in 3 hours'],
  ])('%s → %s', (t, expected) => expect(relative(t, now)).toBe(expected));
});

describe('times', () => {
  it('formats clock times in 12-hour form', () => {
    expect(clockTime('2026-12-08T06:44:00Z')).toBe('6:44 AM');
    expect(clockTime(new Date('2026-12-08T00:05:00Z'))).toBe('12:05 AM');
    expect(clockTime('2026-12-08T12:00:00Z')).toBe('12:00 PM');
    expect(clockTime('2026-12-08T16:44:00Z')).toBe('4:44 PM');
  });

  it('formats wall times and wraps around midnight', () => {
    expect(wallTime(390)).toBe('6:30 AM');
    expect(wallTime(1290)).toBe('9:30 PM');
    expect(wallTime(-30)).toBe('11:30 PM');
    expect(wallTime(1440 + 15)).toBe('12:15 AM');
  });

  it('formats durations and deltas', () => {
    expect(duration(462)).toBe('7h 42m');
    expect(duration(485)).toBe('8h 05m');
    expect(duration(45)).toBe('45m');
    expect(duration(-5)).toBe('0m');
    expect(delta(18)).toBe('+18m');
    expect(delta(-65)).toBe('−1h 05m');
    expect(delta(0)).toBe('±0m');
  });
});

describe('labels', () => {
  it('formats kelvin and coordinates', () => {
    expect(kelvin(6499.6)).toBe('6500K');
    expect(coords({ latitude: 34, longitude: -118.5 })).toBe('34.0°N, 118.5°W');
    expect(coords({ latitude: -33.9, longitude: 151.2 })).toBe('33.9°S, 151.2°E');
  });

  it('labels anchors with offsets', () => {
    expect(anchorLabel({ kind: 'clock', time: 390 })).toBe('6:30 AM');
    expect(anchorLabel({ kind: 'sunset', offsetMinutes: 0 })).toBe('Sunset');
    expect(anchorLabel({ kind: 'sunrise', offsetMinutes: 30 })).toBe('Sunrise + 30m');
    expect(anchorLabel({ kind: 'sunset', offsetMinutes: -20 })).toBe('Sunset − 20m');
  });

  it('describes routines as in the design', () => {
    const [morning, golden, night] = DEFAULT_ROUTINES.items;
    expect(routineWindow(morning!)).toBe('6:30 AM – 8:00 AM · 45m fade');
    expect(routineWindow(golden!)).toBe('Sunset – 9:30 PM · 60m fade');
    expect(routineKelvin(morning!)).toBe('3400K → 6500K');
    expect(routineKelvin(night!)).toBe('1900K');
  });

  it('names alertness levels', () => {
    expect(alertness('readyToWork')).toBe('Ready to Work');
    expect(alertness('readyForSleep')).toBe('Ready for Sleep');
  });

  it('formats dates', () => {
    expect(weekday('2026-12-06')).toBe('Sun');
    expect(weekday('2026-12-07')).toBe('Mon');
    expect(shortDate('2026-12-07')).toBe('Dec 7');
  });

  it.each([
    [0, 'Instant'],
    [2, 'Quick (2s)'],
    [60, 'Smooth (60s)'],
    [299, 'Smooth (299s)'],
    [1800, 'Slow (30m)'],
  ])('speed %i → %s', (s, label) => expect(speedLabel(s)).toBe(label));
});
