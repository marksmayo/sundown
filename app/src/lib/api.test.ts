import { inTauri } from './api';
import { defaultSettings, demoKelvin, demoTrends, MockApi } from './mock-api';
import { tauriApi } from './tauri-api';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn(async () => 'ok') }));
vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn(async (_: string, cb: (e: { payload: unknown }) => void) => {
    cb({ payload: { kelvin: 3400 } });
    return () => {};
  }),
}));

const NOW = new Date('2026-12-08T10:30:00Z');

describe('inTauri', () => {
  it('detects the Tauri shell', () => {
    expect(inTauri({})).toBe(false);
    expect(inTauri({ __TAURI_INTERNALS__: {} })).toBe(true);
    expect(inTauri()).toBe(false);
  });
});

describe('tauriApi', () => {
  beforeEach(() => vi.mocked(invoke).mockClear());

  it('maps every call to its command and arguments', async () => {
    const s = defaultSettings();
    const calls: [Promise<unknown>, string, unknown?][] = [
      [tauriApi.snapshot(), 'snapshot'],
      [tauriApi.forecast(), 'forecast'],
      [tauriApi.trends(30), 'trends', { days: 30 }],
      [tauriApi.setPreset('candlelight'), 'set_preset', { preset: 'candlelight' }],
      [tauriApi.setKelvin(4000), 'set_kelvin', { kelvin: 4000 }],
      [tauriApi.setWakeTime(420), 'set_wake_time', { minutes: 420 }],
      [tauriApi.pause(60), 'pause', { minutes: 60 }],
      [tauriApi.pauseUntilSunrise(), 'pause_until_sunrise'],
      [tauriApi.resume(), 'resume'],
      [tauriApi.preview(null), 'preview', { at: null }],
      [tauriApi.toggleDarkroom(), 'toggle_darkroom'],
      [tauriApi.saveSettings(s), 'save_settings', { settings: s }],
      [tauriApi.updateRoutines(s.routines), 'update_routines', { routines: s.routines }],
      [tauriApi.searchPlaces('lon'), 'search_places', { query: 'lon' }],
      [tauriApi.autoDetect(), 'auto_detect'],
      [tauriApi.solarWindow(1, 2), 'solar_window', { latitude: 1, longitude: 2 }],
      [tauriApi.foregroundApp(), 'foreground_app'],
      [tauriApi.expandColorRange(), 'expand_color_range'],
    ];
    await Promise.all(calls.map(([p]) => p));
    calls.forEach(([, name, args], i) => {
      const call = vi.mocked(invoke).mock.calls[i]!;
      expect(call[0]).toBe(name);
      expect(call[1]).toEqual(args);
    });
  });

  it('forwards status events', async () => {
    const seen: unknown[] = [];
    await tauriApi.onStatus((s) => seen.push(s));
    expect(listen).toHaveBeenCalledWith('status', expect.any(Function));
    expect(seen).toEqual([{ kelvin: 3400 }]);
  });
});

describe('MockApi', () => {
  it('describes a daylight morning in Los Angeles', async () => {
    const api = new MockApi({ now: NOW });
    const snap = await api.snapshot();
    expect(snap.status.kelvin).toBe(6500);
    expect(snap.status.kelvinName).toBe('Crisp Daylight');
    expect(snap.status.periodLabel).toBe('Daylight');
    expect(snap.status.transitionStyle).toBe('Smooth glide');
    expect(snap.forecast).toHaveLength(145);
    expect(snap.presets).toHaveLength(4);
    expect(await api.forecast()).toHaveLength(145);
  });

  it('defaults to 10:30 today and a Blender foreground', async () => {
    const api = new MockApi();
    expect(api.now.getHours()).toBe(10);
    expect(await api.foregroundApp()).toBe('Blender');
    expect(await new MockApi({ foreground: null }).foregroundApp()).toBeNull();
  });

  it('follows the demo day', () => {
    expect(demoKelvin(0.5)).toBe(1900);
    expect(demoKelvin(12)).toBe(6500);
    expect(demoKelvin(18.5)).toBeGreaterThan(3400);
    expect(demoKelvin(18.5)).toBeLessThan(6500);
    expect(demoKelvin(25)).toBe(1900);
  });

  it('emits status on every change and records calls', async () => {
    const api = new MockApi({ now: NOW });
    const seen: number[] = [];
    const off = await api.onStatus((s) => seen.push(s.kelvin));
    await api.pause(60);
    expect((await api.snapshot()).status.periodLabel).toBe('Paused');
    expect((await api.snapshot()).status.disabled[0]!.kind).toBe('paused');
    await api.resume();
    await api.pauseUntilSunrise();
    await api.resume();
    await api.setPreset('studioFocus');
    expect((await api.snapshot()).status.plan.sunset).toBe(5500);
    await api.setKelvin(4000);
    expect((await api.snapshot()).status.plan.day).toBe(4000);
    await api.setWakeTime(420);
    await api.preview('2026-12-08T22:00:00Z');
    expect((await api.snapshot()).status.kelvin).toBeLessThan(2500);
    await api.preview(null);
    await api.toggleDarkroom();
    expect((await api.snapshot()).status.effect).toBe('darkroom');
    await api.updateRoutines({ days: [], items: [] });
    await api.expandColorRange();
    off();
    await api.resume();
    expect(seen).toHaveLength(api.calls.length - 1);
    expect(api.calls).toContain('setPreset:studioFocus');
  });

  it('covers every period and transition style', async () => {
    const api = new MockApi({ now: NOW });
    const labels = new Set<string>();
    for (const h of [5, 6.75, 12, 16.5, 19, 23]) {
      labels.add(new MockApi({ now: new Date(Date.UTC(2026, 11, 8, Math.floor(h), (h % 1) * 60)) }).status().periodLabel);
    }
    expect([...labels]).toEqual(['Bedtime', 'Sunrise', 'Daylight', 'Sunset', 'Evening']);
    const styles = [0, 5, 60, 600].map((s) => {
      api.settings.transitionSpeed = s;
      return api.status().transitionLabel;
    });
    expect(styles).toEqual(['Instant', 'Quick (5s)', 'Smooth (60s)', 'Slow (10m)']);
    for (const k of [5500, 4500, 3200, 2600, 1800]) {
      api.settings.preset = 'custom';
      expect(api.status().preset).toBe('custom');
      void k;
    }
  });

  it('names colours along the scale', async () => {
    const api = new MockApi({ now: NOW });
    const names = [5, 12, 18, 19, 21.5, 23.9].map((h) => {
      api.previewAt = new Date(Date.UTC(2026, 11, 8, Math.floor(h), Math.round((h % 1) * 60))).toISOString();
      return api.status().kelvinName;
    });
    expect(names).toContain('Candle');
    expect(names).toContain('Crisp Daylight');
    expect(names).toContain('Sunset');
    api.settings.location = null;
    expect(api.status().locationIsEstimate).toBe(true);
  });

  it('searches places and coordinates', async () => {
    const api = new MockApi({ now: NOW });
    expect((await api.searchPlaces('lon'))[0]!.name).toBe('London, UK');
    expect(await api.searchPlaces('  ')).toEqual([]);
    expect((await api.searchPlaces('-33.9, 151.2'))[0]!.label).toBe('33.9°S, 151.2°E');
    expect(await api.searchPlaces('99, 10')).toEqual([]);
    expect((await api.autoDetect())!.name).toBe('Los Angeles, CA');
    const w = await api.solarWindow();
    expect(w.sunrise).not.toBeNull();
  });

  it('saves settings as a copy', async () => {
    const api = new MockApi({ now: NOW });
    const s = defaultSettings();
    s.launchAtLogin = false;
    const saved = await api.saveSettings(s);
    s.launchAtLogin = true;
    expect(saved.launchAtLogin).toBe(false);
    expect(api.settings.launchAtLogin).toBe(false);
  });

  it('builds 7- and 30-day trends', () => {
    const week = demoTrends(7);
    expect(week.nights.map((n) => n.night.slice(5))).toEqual(['11-30', '12-01', '12-02', '12-03', '12-04', '12-05', '12-06']);
    expect(week.nights[2]!.quality).toBe('short');
    expect(week.nights[6]!.sleepMinutes).toBe(485);
    expect(demoTrends(30).nights).toHaveLength(30);
    expect(demoTrends(30).avgSleepMinutes).toBe(455);
  });
});
