import { MockApi } from './mock-api';
import { AppState } from './store.svelte';

const NOW = new Date('2026-12-08T10:30:00Z');

async function ready() {
  const api = new MockApi({ now: NOW });
  const app = new AppState(api);
  await app.init();
  return { api, app };
}

describe('AppState', () => {
  it('loads a snapshot, trends and live status', async () => {
    const { api, app } = await ready();
    expect(app.status?.kelvin).toBe(6500);
    expect(app.settings?.locationName).toBe('Los Angeles, CA');
    expect(app.forecast).toHaveLength(145);
    expect(app.presets).toHaveLength(4);
    expect(app.trends?.days).toBe(7);
    await api.toggleDarkroom();
    expect(app.status?.effect).toBe('darkroom');
    app.destroy();
    await api.toggleDarkroom();
    expect(app.status?.effect).toBe('darkroom');
    app.destroy();
  });

  it('switches trend ranges', async () => {
    const { app } = await ready();
    await app.setTrendDays(30);
    expect(app.trendDays).toBe(30);
    expect(app.trends?.nights).toHaveLength(30);
  });

  it('applies presets, kelvin and wake time', async () => {
    const { api, app } = await ready();
    await app.setPreset('candlelight');
    expect(app.status?.preset).toBe('candlelight');
    await app.setKelvin(5000);
    expect(app.settings?.preset).toBe('custom');
    await app.stepWake(15);
    expect(app.settings?.wakeTime).toBe(405);
    app.settings!.wakeTime = 0;
    await app.stepWake(-15);
    expect(api.settings.wakeTime).toBe(1425);
  });

  it('toggles pause and darkroom', async () => {
    const { api, app } = await ready();
    expect(app.paused).toBe(false);
    await app.togglePause();
    expect(app.paused).toBe(true);
    await app.togglePause();
    expect(app.paused).toBe(false);
    expect(api.calls).toEqual(expect.arrayContaining(['pause:60', 'resume']));
    await app.toggleDarkroom();
    expect(app.status?.effect).toBe('darkroom');
  });

  it('previews and clears a preview', async () => {
    const { api, app } = await ready();
    await app.preview(new Date('2026-12-08T23:00:00Z'));
    expect(api.previewAt).toBe('2026-12-08T23:00:00.000Z');
    await app.preview(null);
    expect(api.previewAt).toBeNull();
  });

  it('saves routines and settings', async () => {
    const { api, app } = await ready();
    await app.updateRoutines({ days: [true, false, true, true, true, true, true], items: [] });
    expect(app.settings?.routines.items).toEqual([]);
    const next = { ...app.settings!, launchAtLogin: false };
    expect(await app.saveSettings(next)).toBe(true);
    expect(api.settings.launchAtLogin).toBe(false);
    await app.expandColorRange();
    expect(api.calls).toContain('expandColorRange');
  });

  it('surfaces failures as an error instead of throwing', async () => {
    const { api, app } = await ready();
    api.saveSettings = async () => {
      throw new Error('disk full');
    };
    expect(await app.saveSettings(app.settings!)).toBe(false);
    expect(app.error).toBe('disk full');
    api.setPreset = async () => {
      throw 'nope';
    };
    await app.setPreset('studioFocus');
    expect(app.error).toBeNull(); // cleared by the reload that follows
    await app.setTrendDays(7);
    api.trends = async () => {
      throw 'offline';
    };
    await app.setTrendDays(30);
    expect(app.error).toBe('offline');
  });
});

describe('AppState before loading', () => {
  it('uses safe defaults', async () => {
    const api = new MockApi({ now: NOW });
    const app = new AppState(api);
    expect(app.paused).toBe(false);
    await app.stepWake(15);
    expect(api.settings.wakeTime).toBe(435);
    app.destroy();
  });

  it('treats pause-until-sunrise as paused', async () => {
    const { app } = await ready();
    app.status = { ...app.status!, disabled: [{ kind: 'untilSunrise', until: NOW.toISOString() }] };
    expect(app.paused).toBe(true);
    app.status = { ...app.status!, disabled: [{ kind: 'fullscreen', app: 'game' }] };
    expect(app.paused).toBe(false);
  });
});
