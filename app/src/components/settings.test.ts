import { fireEvent, render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { rig, settle } from '../test/rig';
import SettingsView from './SettingsView.svelte';

async function open(options = {}) {
  const r = await rig(options);
  r.app.view = 'settings';
  render(SettingsView, { app: r.app, initial: r.app.settings! });
  await settle();
  return r;
}

const save = () => userEvent.click(screen.getByRole('button', { name: /Save preferences/ }));

describe('SettingsView', () => {
  it('matches the design copy', async () => {
    await open();
    expect(screen.getByText('Settings & Integrations')).toBeInTheDocument();
    expect(screen.getByText('Smooth (60s)', { selector: '.value' })).toBeInTheDocument();
    expect(screen.getByRole('switch', { name: 'Launch at login' })).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByRole('switch', { name: 'Match cursor warmth' })).toHaveAttribute('aria-checked', 'false');
    expect(screen.getByRole('combobox')).toHaveValue('Los Angeles, CA (34.0°N, 118.5°W)');
    expect(screen.getByText('Sunrise 6:43 AM · Sunset 4:43 PM')).toBeInTheDocument();
    ['Figma', 'DaVinci Resolve', 'Lightroom Classic'].forEach((a) => expect(screen.getByText(a)).toBeInTheDocument());
    expect(screen.getByRole('button', { name: /Add Blender/ })).toBeInTheDocument();
  });

  it('keeps edits as a draft until saved', async () => {
    const { app, api } = await open();
    await userEvent.click(screen.getByRole('switch', { name: 'Match cursor warmth' }));
    expect(api.settings.matchCursorWarmth).toBe(false);
    await userEvent.click(screen.getByRole('button', { name: 'Back' }));
    expect(app.view).toBe('main');
    expect(api.settings.matchCursorWarmth).toBe(false);
  });

  it('saves display, sleep and exclusion changes', async () => {
    const { app, api } = await open();
    await fireEvent.input(screen.getByRole('slider', { name: 'Transition speed' }), { target: { value: '1000' } });
    expect(screen.getByText('Slow (30m)', { selector: '.value' })).toBeInTheDocument();
    await userEvent.click(screen.getByRole('switch', { name: 'Launch at login' }));
    await userEvent.click(screen.getByRole('switch', { name: 'Match cursor warmth' }));
    await userEvent.click(screen.getByRole('switch', { name: 'Dark theme at sunset' }));
    await userEvent.click(screen.getByRole('switch', { name: 'Keyboard shortcuts' }));
    await fireEvent.change(screen.getByLabelText('Hours of sleep'), { target: { value: '20' } });
    await userEvent.click(screen.getByRole('button', { name: 'Remove Figma' }));
    await userEvent.click(screen.getByRole('button', { name: /Add Blender/ }));
    expect(screen.queryByRole('button', { name: /Add Blender/ })).not.toBeInTheDocument();
    await save();
    await settle();
    expect(app.view).toBe('main');
    expect(api.settings).toMatchObject({
      transitionSpeed: 1800,
      launchAtLogin: false,
      matchCursorWarmth: true,
      darkModeAtSunset: true,
      sleepHours: 12,
      hotkeys: { enabled: false },
      disabledApps: ['DaVinci Resolve', 'Lightroom Classic', 'Blender'],
    });
  });

  it('adds an app by name', async () => {
    const { api } = await open({ foreground: null });
    expect(screen.queryByRole('button', { name: /Add Blender/ })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: /Add app/ }));
    await userEvent.type(screen.getByRole('textbox', { name: 'App name' }), 'figma.exe{Enter}');
    expect(screen.getAllByText('Figma')).toHaveLength(1);
    await userEvent.click(screen.getByRole('button', { name: /Add app/ }));
    await userEvent.type(screen.getByRole('textbox', { name: 'App name' }), 'Premiere Pro{Enter}');
    await userEvent.click(screen.getByRole('button', { name: /Add app/ }));
    screen.getByRole('textbox', { name: 'App name' }).blur();
    await settle();
    expect(screen.queryByRole('textbox', { name: 'App name' })).not.toBeInTheDocument();
    await fireEvent.change(screen.getByLabelText('Hours of sleep'), { target: { value: 'x' } });
    await save();
    await settle();
    expect(api.settings.disabledApps).toContain('Premiere Pro');
    expect(api.settings.sleepHours).toBe(8);
  });

  it('copes when the foreground app is unavailable', async () => {
    const r = await rig();
    r.api.foregroundApp = async () => {
      throw new Error('no access');
    };
    render(SettingsView, { app: r.app, initial: r.app.settings! });
    await settle();
    expect(screen.getByRole('button', { name: /Add app/ })).toBeInTheDocument();
  });

  it('searches for a city and saves it', async () => {
    const { api } = await open();
    const input = screen.getByRole('combobox');
    await userEvent.clear(input);
    await userEvent.type(input, 'Lon');
    await userEvent.click(await screen.findByRole('button', { name: /London, UK/ }));
    expect(input).toHaveValue('London, UK (51.5°N, 0.1°W)');
    await save();
    await settle();
    expect(api.settings.location).toEqual({ latitude: 51.5, longitude: -0.1 });
    expect(api.settings.locationName).toBe('London, UK');
  });

  it('accepts coordinates with Enter and dismisses results with Escape', async () => {
    const { api } = await open();
    const input = screen.getByRole('combobox');
    await userEvent.clear(input);
    await userEvent.type(input, 'New');
    expect(await screen.findByRole('listbox')).toBeInTheDocument();
    await userEvent.keyboard('{Escape}');
    expect(screen.queryByRole('listbox')).not.toBeInTheDocument();
    await userEvent.clear(input);
    await userEvent.type(input, '-33.9, 151.2');
    await settle();
    await userEvent.keyboard('{Enter}');
    expect(input).toHaveValue('33.9°S, 151.2°E');
    await save();
    await settle();
    expect(api.settings.locationName).toBeNull();
  });

  it('reports places it cannot find', async () => {
    const { api } = await open();
    const input = screen.getByRole('combobox');
    await userEvent.clear(input);
    await userEvent.type(input, 'Atlantis{Enter}');
    expect(screen.getByText(/Couldn't find that place/)).toBeInTheDocument();
    api.searchPlaces = async () => {
      throw new Error('x');
    };
    await userEvent.type(input, 'x');
    expect(screen.queryByText(/Couldn't find that place/)).not.toBeInTheDocument();
  });

  it('auto-detects the location', async () => {
    const { api } = await open();
    const input = screen.getByRole('combobox');
    await userEvent.clear(input);
    await userEvent.click(screen.getByRole('button', { name: /Auto-detect/ }));
    await settle();
    expect(input).toHaveValue('Los Angeles, CA (34.0°N, 118.5°W)');
    api.autoDetect = async () => null;
    await userEvent.click(screen.getByRole('button', { name: /Auto-detect/ }));
    await settle();
    expect(screen.getByText(/Couldn't find that place/)).toBeInTheDocument();
  });

  it('handles a missing location and solar failures', async () => {
    const r = await rig();
    r.app.settings!.location = null;
    r.api.solarWindow = async () => {
      throw new Error('x');
    };
    const { unmount } = render(SettingsView, { app: r.app, initial: r.app.settings! });
    await settle();
    expect(screen.getByRole('combobox')).toHaveValue('');
    expect(screen.getByText('Set a location to see sunrise and sunset')).toBeInTheDocument();
    unmount();
    r.app.settings!.location = { latitude: 0, longitude: 0 };
    r.app.settings!.locationName = null;
    render(SettingsView, { app: r.app, initial: r.app.settings! });
    await settle();
    expect(screen.getByRole('combobox')).toHaveValue('0.0°N, 0.0°E');
    expect(screen.getByText('Set a location to see sunrise and sunset')).toBeInTheDocument();
  });

  it('shows polar days without a sunrise or sunset', async () => {
    const r = await rig();
    r.api.solarWindow = async () => ({ sunrise: null, sunset: null });
    render(SettingsView, { app: r.app, initial: r.app.settings! });
    await settle();
    expect(screen.getByText('Sunrise — · Sunset —')).toBeInTheDocument();
  });

  it('stays open when saving fails', async () => {
    const { app, api } = await open();
    api.saveSettings = async () => {
      throw new Error('disk full');
    };
    await save();
    await settle();
    expect(app.view).toBe('settings');
    expect(screen.getByRole('alert')).toHaveTextContent('disk full');
  });
});
