import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, userEvent, within } from 'storybook/test';
import { ChoiceSurface } from './choice-surface';

const meta = {
  title: 'Shared/UI/ChoiceSurface',
  component: ChoiceSurface,
  args: {
    kind: 'dialog',
    title: 'Agents',
    closeLabel: 'Close',
    value: 'planner',
    onChoose: fn(),
    onClose: fn(),
    options: [
      { value: 'planner', label: 'Planner', hint: 'Claude Code' },
      { value: 'builder', label: 'Builder', hint: 'Codex' },
      {
        value: 'long',
        label: 'A reviewer with an unusually long name that cannot fit in one line of the drawer',
        title: 'A reviewer with an unusually long name that cannot fit in one line of the drawer',
        hint: 'Claude Code',
      },
      { value: 'off', label: 'No tool yet', disabled: true },
    ],
  },
} satisfies Meta<typeof ChoiceSurface>;

export default meta;
type Story = StoryObj<typeof meta>;

/** A dialog on the PC board: single-choice rows of one height, the chosen one checked. */
export const Dialog: Story = {
  play: async () => {
    const drawer = within(document.body).getByRole('dialog', { name: 'Agents' });
    await expect(within(drawer).getAllByRole('radio')).toHaveLength(4);
    await expect(within(drawer).getByRole('radio', { name: /Planner/ })).toHaveAttribute(
      'aria-checked',
      'true',
    );
    await expect(within(drawer).getByRole('radio', { name: /No tool yet/ })).toBeDisabled();
  },
};

/** The same choice as a bottom sheet on a phone. */
export const Sheet: Story = {
  args: { kind: 'sheet' },
  parameters: { storyFrame: 'monitor' },
  globals: { width: 'phone-375' },
  play: async () => {
    await expect(within(document.body).getByRole('dialog', { name: 'Agents' })).toBeVisible();
  },
};

/** Choosing a row reports its value. */
export const Chooses: Story = {
  play: async ({ args }) => {
    await userEvent.click(within(document.body).getByRole('radio', { name: /Builder/ }));
    await expect(args.onChoose).toHaveBeenCalledWith('builder');
  },
};

/** The arrow keys move between the rows, skip a disabled one, and Enter chooses. */
export const Keyboard: Story = {
  play: async ({ args }) => {
    const drawer = within(document.body).getByRole('dialog', { name: 'Agents' });
    await expect(within(drawer).getByRole('radio', { name: /Planner/ })).toHaveFocus();
    await userEvent.keyboard('{ArrowDown}');
    await expect(within(drawer).getByRole('radio', { name: /Builder/ })).toHaveFocus();
    await userEvent.keyboard('{Enter}');
    await expect(args.onChoose).toHaveBeenCalledWith('builder');
  },
};

/** A long label is cut inside its row, and the full name is the tooltip. */
export const LongLabel: Story = {
  args: { value: 'long' },
  globals: { locale: 'ja', mode: 'dark' },
  play: async () => {
    const row = within(document.body).getByRole('radio', { name: /unusually long name/ });
    await expect(row).toHaveAttribute('title', expect.stringContaining('unusually long name'));
    await expect(row.scrollWidth).toBeLessThanOrEqual(row.clientWidth + 1);
  },
};
