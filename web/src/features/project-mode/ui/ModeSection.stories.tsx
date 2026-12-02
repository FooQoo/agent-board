import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fireEvent, fn, screen, userEvent, waitFor, within } from 'storybook/test';
import { SPARRING } from '../model';
import { ModeSection } from './ModeSection';

const SCHEDULE = { enabled: true, start: '23:00', end: '08:00' };
const SCHEDULED = { ...SPARRING, schedule: SCHEDULE };

// Sleep settings in the settings dialog.
const meta = {
  title: 'ProjectMode/ModeSection',
  component: ModeSection,
  args: { mode: SPARRING, onSaveSchedule: fn(), onFollowSchedule: fn() },
  decorators: [
    (Story) => (
      <div style={{ maxWidth: 560, padding: 16 }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof ModeSection>;
export default meta;
type Story = StoryObj<typeof meta>;

/** The open picker; it is drawn in a popover outside the section. */
const picker = (name: string) => screen.findByRole('dialog', { name });

/** The project settings have yet to load. */
export const Unknown: Story = {
  args: { mode: null },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(canvas.getByRole('checkbox', { name: 'Sleep on a schedule' })).toBeDisabled();
    await expect(canvas.getByRole('button', { name: /^From:/ })).toBeDisabled();
    await expect(canvas.getByRole('button', { name: /^Until:/ })).toBeDisabled();
  },
};

/** A refused save leaves the value as it was and says so. */
export const SaveFailed: Story = {
  args: { failed: true },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByRole('alert')).toBeVisible();
  },
};

/** The saved daily window is enabled; both pickers show the saved times. */
export const BySchedule: Story = {
  args: {
    mode: {
      ...SPARRING,
      mode: 'sleep',
      modeSource: 'schedule',
      until: '2026-11-24T08:00:00',
      schedule: SCHEDULE,
    },
  },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(canvas.getByLabelText('Sleep on a schedule')).toBeChecked();
    await expect(canvas.getByRole('button', { name: 'From: 23:00' })).toHaveTextContent('23:00');
    await expect(canvas.getByRole('button', { name: 'Until: 08:00' })).toHaveTextContent('08:00');
  },
};

/** The mouse picks an hour and a minute; only Set saves them. */
export const PickWithMouse: Story = {
  args: { mode: SCHEDULED },
  play: async ({ canvasElement, args }) => {
    await userEvent.click(within(canvasElement).getByRole('button', { name: 'From: 23:00' }));
    const pop = within(await picker('From'));
    await expect(pop.getByRole('listbox', { name: 'Hour' })).toHaveFocus();
    await userEvent.click(
      within(pop.getByRole('listbox', { name: 'Hour' })).getByRole('option', { name: '22' }),
    );
    await userEvent.click(
      within(pop.getByRole('listbox', { name: 'Minute' })).getByRole('option', { name: '45' }),
    );
    await expect(args.onSaveSchedule).not.toHaveBeenCalled();
    await userEvent.click(pop.getByRole('button', { name: 'Set' }));
    await expect(args.onSaveSchedule).toHaveBeenCalledWith({ ...SCHEDULE, start: '22:45' });
  },
};

/** The arrow keys move through each column, Tab goes from hours to minutes, and Enter sets the time. */
export const PickWithKeyboard: Story = {
  args: { mode: SCHEDULED },
  play: async ({ canvasElement, args }) => {
    within(canvasElement).getByRole('button', { name: 'Until: 08:00' }).focus();
    await userEvent.keyboard('{Enter}');
    const pop = within(await picker('Until'));
    const hours = pop.getByRole('listbox', { name: 'Hour' });
    await waitFor(() => expect(hours).toHaveFocus());
    await userEvent.keyboard('{ArrowUp}');
    await expect(within(hours).getByRole('option', { name: '07' })).toHaveAttribute(
      'aria-selected',
      'true',
    );
    await userEvent.tab();
    await expect(pop.getByRole('listbox', { name: 'Minute' })).toHaveFocus();
    await userEvent.keyboard('{End}');
    await expect(args.onSaveSchedule).not.toHaveBeenCalled();
    await userEvent.keyboard('{Enter}');
    await expect(args.onSaveSchedule).toHaveBeenCalledWith({ ...SCHEDULE, end: '07:59' });
  },
};

/** Cancel and Escape close the picker and keep the saved time. */
export const CancelKeepsSaved: Story = {
  args: { mode: SCHEDULED },
  play: async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    await userEvent.click(canvas.getByRole('button', { name: 'From: 23:00' }));
    let pop = within(await picker('From'));
    await userEvent.click(
      within(pop.getByRole('listbox', { name: 'Hour' })).getByRole('option', { name: '20' }),
    );
    await userEvent.click(pop.getByRole('button', { name: 'Cancel' }));
    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'From' })).toBeNull());
    await userEvent.click(canvas.getByRole('button', { name: 'From: 23:00' }));
    pop = within(await picker('From'));
    // Reopened, the picker starts again from the saved time.
    await expect(
      within(pop.getByRole('listbox', { name: 'Hour' })).getByRole('option', { name: '23' }),
    ).toHaveAttribute('aria-selected', 'true');
    await userEvent.keyboard('{ArrowDown}{Escape}');
    await waitFor(() => expect(screen.queryByRole('dialog', { name: 'From' })).toBeNull());
    await expect(args.onSaveSchedule).not.toHaveBeenCalled();
  },
};

/** A start equal to the end cannot be set; a window across midnight can. */
export const SameTimeRefused: Story = {
  args: { mode: SCHEDULED },
  play: async ({ canvasElement, args }) => {
    await userEvent.click(within(canvasElement).getByRole('button', { name: 'From: 23:00' }));
    const pop = within(await picker('From'));
    await userEvent.click(
      within(pop.getByRole('listbox', { name: 'Hour' })).getByRole('option', { name: '08' }),
    );
    await userEvent.click(
      within(pop.getByRole('listbox', { name: 'Minute' })).getByRole('option', { name: '00' }),
    );
    await expect(pop.getByText('Choose a time different from the other end.')).toBeVisible();
    await expect(pop.getByRole('button', { name: 'Set' })).toBeDisabled();
    await userEvent.keyboard('{Enter}');
    await expect(args.onSaveSchedule).not.toHaveBeenCalled();
    // 21:30 to 08:00 crosses midnight and is saved.
    await userEvent.click(
      within(pop.getByRole('listbox', { name: 'Hour' })).getByRole('option', { name: '21' }),
    );
    await userEvent.click(
      within(pop.getByRole('listbox', { name: 'Minute' })).getByRole('option', { name: '30' }),
    );
    await userEvent.click(pop.getByRole('button', { name: 'Set' }));
    await expect(args.onSaveSchedule).toHaveBeenCalledWith({ ...SCHEDULE, start: '21:30' });
  },
};

/** The phone keeps the native time fields and saves on change, as before. */
export const Phone: Story = {
  args: { mode: SCHEDULED, phone: true },
  play: async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    await expect(canvas.getByLabelText('From')).toHaveValue('23:00');
    await expect(canvas.getByLabelText('Until')).toHaveValue('08:00');
    fireEvent.change(canvas.getByLabelText('From'), { target: { value: '22:00' } });
    await expect(args.onSaveSchedule).toHaveBeenCalledWith({ ...SCHEDULE, start: '22:00' });
    fireEvent.change(canvas.getByLabelText('Until'), { target: { value: '07:30' } });
    await expect(args.onSaveSchedule).toHaveBeenCalledWith({ ...SCHEDULE, end: '07:30' });
  },
};

/** A manual mode overrides the window: the settings offer to follow the schedule again. */
export const ManualOverSchedule: Story = {
  args: { mode: { ...SPARRING, manual: 'sparring', schedule: SCHEDULE } },
  play: async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    await expect(canvas.getByText(/Set by hand/)).toBeVisible();
    await userEvent.click(canvas.getByRole('button', { name: 'Follow the schedule' }));
    await expect(args.onFollowSchedule).toHaveBeenCalled();
  },
};

/** Turning the window on saves it with its times. */
export const TurnOnSchedule: Story = {
  args: { mode: { ...SPARRING, schedule: { ...SCHEDULE, enabled: false } } },
  play: async ({ canvasElement, args }) => {
    await userEvent.click(within(canvasElement).getByLabelText('Sleep on a schedule'));
    await expect(args.onSaveSchedule).toHaveBeenCalledWith(SCHEDULE);
  },
};

/** The sleep row on a phone, in Japanese and dark. */
export const PhoneJapaneseDark: Story = {
  args: { mode: SCHEDULED, phone: true },
  globals: { width: 'phone-375', locale: 'ja', mode: 'dark' },
};

/** The sleep row on the PC in Japanese and dark. */
export const DesktopJapaneseDark: Story = {
  args: { mode: SCHEDULED },
  globals: { locale: 'ja', mode: 'dark' },
};
