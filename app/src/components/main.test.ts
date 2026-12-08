import { fireEvent, render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import App from '../App.svelte';
import { AppState } from '../lib/store.svelte';
import { MockApi } from '../lib/mock-api';
import { NOW, rig, settle } from '../test/rig';
import AnalyticsCard from './AnalyticsCard.svelte';
import Header from './Header.svelte';
import PresetsCard from './PresetsCard.svelte';
import RhythmCard from './RhythmCard.svelte';
import TemperatureCard from './TemperatureCard.svelte';
import WakeCard from './WakeCard.svelte';
import WarningBanner from './WarningBanner.svelte';

describe('App', () => {
  it('shows a loading state, then the main view, then settings', async () => {
    const app = new AppState(new MockApi({ now: NOW }));
    render(App, { app });
    expect(screen.getByRole('status')).toHaveTextContent('Starting Sundown');
    expect(await screen.findByText('24-hour circadian rhythm')).toBeInTheDocument();
    expect(screen.getByText('Automated routine scheduler')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Settings' }));
    expect(await screen.findByText('Settings & Integrations')).toBeInTheDocument();
  });

  it('shows start-up errors', async () => {
    const api = new MockApi({ now: NOW });
    api.snapshot = async () => {
      throw new Error('engine offline');
    };
    render(App, { app: new AppState(api) });
    expect(await screen.findByText('engine offline')).toBeInTheDocument();
  });

  it('hides sleep analytics when insights are off', async () => {
    const { app, api } = await rig();
    api.settings.sleepInsights = false;
    render(App, { app });
    await settle();
    expect(screen.queryByText('Daily sleep analytics & trends')).not.toBeInTheDocument();
  });
});

describe('Header', () => {
  it('shows the period, headline and pause control', async () => {
    const { app, api } = await rig();
    render(Header, { app });
    expect(screen.getByText('Daylight')).toBeInTheDocument();
    expect(screen.getByText('The sun is up. Light is making your body earlier.')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: /Pause 1h/ }));
    expect(api.calls).toContain('pause:60');
    expect(await screen.findByRole('button', { name: /Resume/ })).toBeInTheDocument();
    expect(screen.getByText('Paused')).toHaveClass('paused');
  });
});

describe('WarningBanner', () => {
  it('lists each warning once and offers to expand the colour range', async () => {
    const { app, api } = await rig();
    app.status = {
      ...app.status!,
      warnings: [
        { kind: 'rangeLimited', display: 'A', strength: 0.5 },
        { kind: 'rangeLimited', display: 'B', strength: 0.5 },
        { kind: 'conflict', display: 'A' },
        { kind: 'locationEstimated' },
      ],
    };
    render(WarningBanner, { app });
    expect(screen.getAllByRole('status')).toHaveLength(2);
    await userEvent.click(screen.getByRole('button', { name: 'Expand colour range' }));
    expect(api.calls).toContain('expandColorRange');
  });

  it('shows errors', async () => {
    const { app } = await rig();
    app.error = 'Something broke';
    render(WarningBanner, { app });
    expect(screen.getByRole('alert')).toHaveTextContent('Something broke');
  });
});

describe('RhythmCard', () => {
  it('summarises the day', async () => {
    const { app } = await rig();
    render(RhythmCard, { app });
    expect(screen.getByText(/Circadian response: 65% · Ready to Work/)).toBeInTheDocument();
    expect(screen.getByText(/Sunrise: 4 hours ago · Wake: 4 hours ago/)).toBeInTheDocument();
    expect(screen.getByText('10:30 AM')).toBeInTheDocument();
    ['12 AM', '6 AM', '12 PM', '6 PM', '11 PM'].forEach((l) => expect(screen.getByText(l)).toBeInTheDocument());
  });

  it('says when there is no sunrise', async () => {
    const { app } = await rig();
    app.status = { ...app.status!, todaySunrise: null, sun: { ...app.status!.sun, previousSunrise: null } };
    render(RhythmCard, { app });
    expect(screen.getByText(/No sunrise today/)).toBeInTheDocument();
  });

  it('previews by dragging the curve', async () => {
    const { app, api } = await rig();
    render(RhythmCard, { app });
    const chart = screen.getByRole('slider');
    chart.getBoundingClientRect = () => ({ left: 0, top: 0, width: 520, height: 94, right: 520, bottom: 94, x: 0, y: 0, toJSON() {} });
    await fireEvent.pointerMove(chart, { clientX: 100 }); // not dragging: ignored
    expect(api.calls.filter((c) => c.startsWith('preview'))).toHaveLength(0);
    await fireEvent.pointerDown(chart, { clientX: 520 * (22 / 24), pointerId: 1 });
    await settle();
    expect(api.previewAt).toBe('2026-12-08T22:00:00.000Z');
    expect(chart).toHaveAttribute('aria-valuetext', '10:00 PM');
    await fireEvent.pointerMove(chart, { clientX: 520 * (23 / 24) });
    expect(chart).toHaveAttribute('aria-valuetext', '11:00 PM');
    vi.useFakeTimers({ toFake: ['Date'] });
    vi.setSystemTime(Date.now() + 1000);
    await fireEvent.pointerMove(chart, { clientX: 520 * (21 / 24) });
    vi.useRealTimers();
    await settle();
    expect(api.previewAt).toBe('2026-12-08T21:00:00.000Z');
    await fireEvent.pointerUp(chart);
    await settle();
    expect(api.previewAt).toBeNull();
    await fireEvent.pointerUp(chart); // already released
    expect(chart).toHaveAttribute('aria-valuetext', '10:30 AM');
  });

  it('previews with the keyboard', async () => {
    const { app, api } = await rig();
    render(RhythmCard, { app });
    const chart = screen.getByRole('slider');
    await fireEvent.keyDown(chart, { key: 'ArrowRight' });
    await fireEvent.keyDown(chart, { key: 'ArrowRight' });
    expect(chart).toHaveAttribute('aria-valuetext', '11:00 AM');
    await fireEvent.keyDown(chart, { key: 'ArrowLeft' });
    expect(chart).toHaveAttribute('aria-valuetext', '10:45 AM');
    await fireEvent.keyDown(chart, { key: 'a' });
    await fireEvent.keyDown(chart, { key: 'Escape' });
    await settle();
    expect(api.previewAt).toBeNull();
    expect(chart).toHaveAttribute('aria-valuetext', '10:30 AM');
  });
});

describe('TemperatureCard', () => {
  it('shows the current colour and sets a custom one', async () => {
    const { app, api } = await rig();
    render(TemperatureCard, { app });
    expect(screen.getByText('6500K')).toBeInTheDocument();
    expect(screen.getByText('Crisp Daylight')).toBeInTheDocument();
    const slider = screen.getByRole('slider', { name: 'Colour temperature' });
    const names: string[] = [];
    for (const pos of [0.9, 0.7, 0.55, 0.4, 0.25, 0.05]) {
      await fireEvent.input(slider, { target: { value: String(pos * 1000) } });
      names.push(slider.getAttribute('aria-valuetext')!);
    }
    expect(names).toEqual(['5900K Sunlight', '4650K Soft White', '3700K Sunset', '3100K Sunset', '2650K Incandescent', '2050K Candle']);
    await fireEvent.change(slider, { target: { value: '500' } });
    await settle();
    expect(api.calls).toContain('setKelvin:3400');
    expect(app.settings?.preset).toBe('custom');
  });

  it('toggles darkroom and names the active routine', async () => {
    const { app } = await rig();
    app.status = { ...app.status!, routine: 'Deep Night Candlelight' };
    render(TemperatureCard, { app });
    expect(screen.getByText('Set by “Deep Night Candlelight”')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Darkroom mode' }));
    expect(screen.getByRole('button', { name: 'Darkroom mode' })).toHaveAttribute('aria-pressed', 'true');
  });
});

describe('PresetsCard', () => {
  it('highlights the active preset and switches', async () => {
    const { app } = await rig();
    render(PresetsCard, { app });
    expect(screen.getByText('Smooth glide')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Recommended/ })).toHaveAttribute('aria-pressed', 'true');
    await userEvent.click(screen.getByRole('button', { name: /Candlelight/ }));
    expect(screen.getByRole('button', { name: /Candlelight/ })).toHaveAttribute('aria-pressed', 'true');
    await app.setKelvin(4000);
    expect(await screen.findByText(/Custom colours in use/)).toBeInTheDocument();
  });
});

describe('WakeCard', () => {
  it('steps the wake time and opens location settings', async () => {
    const { app } = await rig();
    render(WakeCard, { app });
    expect(screen.getByText('6:30 AM')).toBeInTheDocument();
    expect(screen.getByText('Los Angeles, CA')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Later wake time' }));
    expect(await screen.findByText('6:45 AM')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Earlier wake time' }));
    await userEvent.click(screen.getByRole('button', { name: 'Earlier wake time' }));
    expect(await screen.findByText('6:15 AM')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: /34.0°N, 118.5°W/ }));
    expect(app.view).toBe('settings');
  });

  it('labels estimated and custom locations', async () => {
    const { app } = await rig();
    app.status = { ...app.status!, locationName: null, locationIsEstimate: true };
    const { unmount } = render(WakeCard, { app });
    expect(screen.getByText('Estimated location')).toBeInTheDocument();
    unmount();
    app.status = { ...app.status!, locationName: null, locationIsEstimate: false };
    app.settings = null;
    render(WakeCard, { app });
    expect(screen.getByText('Custom location')).toBeInTheDocument();
  });
});

describe('AnalyticsCard', () => {
  it('shows the weekly stats and bars', async () => {
    const { app } = await rig();
    render(AnalyticsCard, { app });
    expect(screen.getByText('7h 42m')).toBeInTheDocument();
    expect(screen.getByText('+18m vs prior week')).toBeInTheDocument();
    expect(screen.getByText('94%')).toBeInTheDocument();
    expect(screen.getByText('Warmth active by 8:30 PM')).toBeInTheDocument();
    expect(screen.getByText('12 nights')).toBeInTheDocument();
    expect(screen.getByText('Consistent 6:30 AM wake')).toBeInTheDocument();
    expect(screen.getByText('Sun · 8h 05m · 2300K avg')).toBeInTheDocument();
    const bars = screen.getAllByRole('button', { name: /h \d\dm/ });
    expect(bars).toHaveLength(7);
    expect(within(bars[0]!).getByText('Mon')).toBeInTheDocument();
    await userEvent.click(bars[2]!);
    expect(screen.getByText('Wed · 6h 04m · 3100K avg')).toBeInTheDocument();
  });

  it('switches to 30 days with sparse date labels', async () => {
    const { app } = await rig();
    render(AnalyticsCard, { app });
    await userEvent.click(screen.getByRole('button', { name: '30 Days' }));
    expect(await screen.findByText('30-day evening wind-down & melatonin protection')).toBeInTheDocument();
    expect(screen.getByText('+6m vs prior month')).toBeInTheDocument();
    expect(screen.getByText('Dec 6')).toBeInTheDocument();
  });

  it('explains an empty history', async () => {
    const { app } = await rig();
    app.trends = {
      days: 7,
      nights: [{ night: '2026-12-06', sleepMinutes: null, avgKelvin: null, shieldPercent: null, quality: 'noData' }],
      avgSleepMinutes: null,
      sleepDeltaMinutes: null,
      shieldPercent: null,
      warmBy: null,
      streakNights: 1,
    };
    render(AnalyticsCard, { app });
    expect(screen.getByText(/learns your evenings/)).toBeInTheDocument();
    expect(screen.getByText('Building your baseline')).toBeInTheDocument();
    expect(screen.getByText('No evenings recorded yet')).toBeInTheDocument();
    expect(screen.getByText('1 night')).toBeInTheDocument();
  });

  it('copes with no trends at all', async () => {
    const { app } = await rig();
    app.trends = null;
    app.settings = null;
    render(AnalyticsCard, { app });
    expect(screen.getByText('0 nights')).toBeInTheDocument();
    expect(screen.getByText('Consistent 7:00 AM wake')).toBeInTheDocument();
  });
});

describe('before the engine answers', () => {
  it('renders every card without data', async () => {
    const app = new AppState(new MockApi({ now: NOW }));
    for (const card of [Header, RhythmCard, TemperatureCard, PresetsCard, WakeCard, AnalyticsCard]) {
      const { unmount } = render(card, { app });
      unmount();
    }
    render(TemperatureCard, { app });
    expect(screen.getByText('6500K')).toBeInTheDocument();
  });
});
