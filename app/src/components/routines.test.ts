import { fireEvent, render, screen, within } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { rig, settle } from '../test/rig';
import RoutinesCard from './RoutinesCard.svelte';

describe('RoutinesCard', () => {
  it('lists the routines from the design', async () => {
    const { app } = await rig();
    render(RoutinesCard, { app });
    expect(screen.getByText('Morning Daylight Ramp')).toBeInTheDocument();
    expect(screen.getByText('6:30 AM – 8:00 AM · 45m fade')).toBeInTheDocument();
    expect(screen.getByText('3400K → 6500K')).toBeInTheDocument();
    expect(screen.getByText('Sunset – 9:30 PM · 60m fade')).toBeInTheDocument();
    expect(screen.getByText('1900K')).toBeInTheDocument();
    expect(screen.getAllByRole('switch')).toHaveLength(3);
  });

  it('toggles days and routines', async () => {
    const { app, api } = await rig();
    render(RoutinesCard, { app });
    await userEvent.click(screen.getByRole('button', { name: 'Saturday' }));
    await settle();
    expect(api.settings.routines.days[5]).toBe(false);
    expect(screen.getByRole('button', { name: 'Saturday' })).toHaveAttribute('aria-pressed', 'false');
    await userEvent.click(screen.getByRole('switch', { name: 'Enable Golden Hour Wind-Down' }));
    await settle();
    expect(api.settings.routines.items[1]!.enabled).toBe(false);
  });

  it('adds a routine with the editor', async () => {
    const { app, api } = await rig();
    render(RoutinesCard, { app });
    await userEvent.click(screen.getByRole('button', { name: /Add routine/ }));
    await userEvent.type(screen.getByRole('textbox', { name: 'Routine name' }), 'Reading light');
    await fireEvent.change(screen.getByLabelText('Starts anchor'), { target: { value: 'sunset' } });
    await fireEvent.change(screen.getByLabelText('Starts offset minutes'), { target: { value: '30' } });
    await fireEvent.change(screen.getByLabelText('Ends time'), { target: { value: '22:15' } });
    await userEvent.click(screen.getByRole('checkbox', { name: 'Fade from a fixed colour' }));
    await fireEvent.change(screen.getByLabelText('From kelvin'), { target: { value: '4000' } });
    await userEvent.clear(screen.getByLabelText('To kelvin'));
    await userEvent.type(screen.getByLabelText('To kelvin'), '2500');
    await userEvent.clear(screen.getByLabelText('Fade minutes'));
    await userEvent.type(screen.getByLabelText('Fade minutes'), '90');
    await userEvent.selectOptions(screen.getByLabelText('Icon'), 'candle');
    await userEvent.click(screen.getByRole('button', { name: 'Save routine' }));
    await settle();
    const added = api.settings.routines.items[3]!;
    expect(added).toMatchObject({
      id: 'routine-4',
      name: 'Reading light',
      icon: 'candle',
      start: { kind: 'sunset', offsetMinutes: 30 },
      end: { kind: 'clock', time: 1335 },
      from: 4000,
      to: 2500,
      fadeMinutes: 90,
    });
    expect(await screen.findByText('Sunset + 30m – 10:15 PM · 90m fade')).toBeInTheDocument();
  });

  it('gives unnamed routines a name and unique id', async () => {
    const { app, api } = await rig();
    api.settings.routines.items[0]!.id = 'routine-4';
    await app.reload();
    render(RoutinesCard, { app });
    await userEvent.click(screen.getByRole('button', { name: /Add routine/ }));
    await fireEvent.change(screen.getByLabelText('Ends anchor'), { target: { value: 'sunrise' } });
    await fireEvent.change(screen.getByLabelText('Ends anchor'), { target: { value: 'clock' } });
    await userEvent.click(screen.getByRole('button', { name: 'Save routine' }));
    await settle();
    expect(api.settings.routines.items[3]).toMatchObject({ id: 'routine-5', name: 'New routine', from: null, end: { kind: 'clock', time: 1260 } });
  });

  it('edits, cancels and deletes routines', async () => {
    const { app, api } = await rig();
    render(RoutinesCard, { app });
    await userEvent.click(screen.getByRole('button', { name: /Add routine/ }));
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(screen.queryByRole('button', { name: 'Save routine' })).not.toBeInTheDocument();

    await userEvent.click(screen.getByText('Deep Night Candlelight'));
    const name = screen.getByRole('textbox', { name: 'Routine name' });
    expect(name).toHaveValue('Deep Night Candlelight');
    await userEvent.clear(name);
    await userEvent.type(name, 'Night');
    await userEvent.click(screen.getByRole('button', { name: 'Save routine' }));
    await settle();
    expect(api.settings.routines.items[2]).toMatchObject({ id: 'deep-night', name: 'Night' });

    await userEvent.click(screen.getByText('Morning Daylight Ramp'));
    expect(screen.getByLabelText('From kelvin')).toHaveValue(3400);
    await userEvent.click(screen.getByRole('button', { name: 'Delete' }));
    await settle();
    expect(api.settings.routines.items.map((r) => r.id)).toEqual(['golden-hour', 'deep-night']);
  });

  it('shows an empty state', async () => {
    const { app } = await rig();
    await app.updateRoutines({ days: [true, true, true, true, true, true, true], items: [] });
    render(RoutinesCard, { app });
    expect(screen.getByText(/No routines yet/)).toBeInTheDocument();
  });

  it('copes with missing settings', async () => {
    const { app } = await rig();
    app.settings = null;
    render(RoutinesCard, { app });
    const days = screen.getByRole('group', { name: 'Days routines run' });
    expect(within(days).getAllByRole('button')[0]).toHaveAttribute('aria-pressed', 'false');
  });
});
