import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fireEvent, fn, userEvent, within } from 'storybook/test';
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

/** Replaces the text of a time field with what the keyboard types. */
async function retype(field: HTMLElement, text: string) {
  await userEvent.clear(field);
  await userEvent.type(field, text);
}

/** The project settings have yet to load. */
export const Unknown: Story = {
  args: { mode: null },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(canvas.getByRole('checkbox', { name: 'Sleep on a schedule' })).toBeDisabled();
    await expect(canvas.getByRole('textbox', { name: 'From' })).toBeDisabled();
    await expect(canvas.getByRole('textbox', { name: 'Until' })).toBeDisabled();
  },
};

/** A refused save leaves the value as it was and says so. */
export const SaveFailed: Story = {
  args: { failed: true },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByRole('alert')).toBeVisible();
  },
};

/** The saved daily window is enabled; both fields show the saved times. */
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
    await expect(canvas.getByRole('textbox', { name: 'From' })).toHaveValue('23:00');
    await expect(canvas.getByRole('textbox', { name: 'Until' })).toHaveValue('08:00');
  },
};

/** Typing saves nothing; Enter commits the typed time, and Tab moves on and commits too. */
export const TypeAndConfirm: Story = {
  args: { mode: SCHEDULED },
  play: async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    const from = canvas.getByRole('textbox', { name: 'From' });
    const until = canvas.getByRole('textbox', { name: 'Until' });
    await retype(from, '22:45');
    await expect(args.onSaveSchedule).not.toHaveBeenCalled();
    await userEvent.keyboard('{Enter}');
    await expect(args.onSaveSchedule).toHaveBeenCalledWith({ ...SCHEDULE, start: '22:45' });
    // The arrow keys move the caret; they do not change the time.
    await userEvent.click(until);
    await userEvent.keyboard('{ArrowUp}{ArrowDown}');
    await expect(until).toHaveValue('08:00');
    // Digits without the colon read as HH:mm; Tab leaves the field and commits.
    await retype(until, '730');
    await userEvent.tab();
    await expect(until).not.toHaveFocus();
    await expect(args.onSaveSchedule).toHaveBeenLastCalledWith({ ...SCHEDULE, end: '07:30' });
  },
};

/** Escape puts the saved time back without saving. */
export const EscapeKeepsSaved: Story = {
  args: { mode: SCHEDULED },
  play: async ({ canvasElement, args }) => {
    const from = within(canvasElement).getByRole('textbox', { name: 'From' });
    await retype(from, '20:1');
    await userEvent.keyboard('{Escape}');
    await expect(from).toHaveValue('23:00');
    await userEvent.tab();
    await expect(args.onSaveSchedule).not.toHaveBeenCalled();
  },
};

/** An unfinished or invalid time is not saved and says why; the field keeps the typed text. */
export const InvalidRefused: Story = {
  args: { mode: SCHEDULED },
  play: async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    const from = canvas.getByRole('textbox', { name: 'From' });
    for (const text of ['22:', '24:00', '12:60', 'ab']) {
      await retype(from, text);
      await userEvent.keyboard('{Enter}');
      await expect(from).toHaveValue(text);
      await expect(from).toHaveAttribute('aria-invalid', 'true');
      await expect(from).toHaveAccessibleDescription(
        'Enter a time from 00:00 to 23:59, such as 23:30.',
      );
    }
    await userEvent.tab();
    await expect(args.onSaveSchedule).not.toHaveBeenCalled();
    // Typing again clears the reason until the next commit.
    await retype(from, '21:00');
    await expect(from).not.toHaveAttribute('aria-invalid');
  },
};

/** A start equal to the end cannot be set; a window across midnight can. */
export const SameTimeRefused: Story = {
  args: { mode: SCHEDULED },
  play: async ({ canvasElement, args }) => {
    const from = within(canvasElement).getByRole('textbox', { name: 'From' });
    await retype(from, '08:00');
    await userEvent.keyboard('{Enter}');
    await expect(from).toHaveAccessibleDescription('Enter a time different from the other end.');
    await expect(args.onSaveSchedule).not.toHaveBeenCalled();
    // 21:30 to 08:00 crosses midnight and is saved.
    await retype(from, '21:30');
    await userEvent.keyboard('{Enter}');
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

/** A refused time on the PC in Japanese and dark: the reason sits under its field. */
export const InvalidJapaneseDark: Story = {
  args: { mode: SCHEDULED },
  globals: { locale: 'ja', mode: 'dark' },
  play: async ({ canvasElement }) => {
    const from = within(canvasElement).getByRole('textbox', { name: '開始' });
    await retype(from, '25:00');
    await userEvent.keyboard('{Enter}');
    await expect(from).toHaveAttribute('aria-invalid', 'true');
  },
};
