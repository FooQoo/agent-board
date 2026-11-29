import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, userEvent, within } from 'storybook/test';
import { StartConfirm } from './StartConfirm';

const meta = {
  title: 'Tasks/StartConfirm',
  component: StartConfirm,
  args: {
    kind: 'dialog',
    task: { id: 12, title: 'Draft the release notes', assignedAgent: { id: 'A-2', name: 'Coder' } },
    busy: false,
    onYes: fn(),
    onNo: fn(),
  },
} satisfies Meta<typeof StartConfirm>;
export default meta;
type Story = StoryObj<typeof meta>;

/** The question after a move to Todo or Doing: Yes and No are the same size, and Yes starts the agent. */
export const Dialog: Story = {
  play: async ({ args }) => {
    const dialog = within(document.body).getByRole('dialog', {
      name: 'Start the assigned agent now?',
    });
    await expect(dialog).toHaveTextContent('Draft the release notes');
    const no = within(dialog).getByRole('button', { name: 'No' });
    const yes = within(dialog).getByRole('button', { name: 'Yes' });
    await expect(Math.abs(no.offsetWidth - yes.offsetWidth)).toBeLessThan(2);
    await userEvent.click(yes);
    await expect(args.onYes).toHaveBeenCalledOnce();
    await userEvent.click(no);
    await expect(args.onNo).toHaveBeenCalledOnce();
  },
};

/** On a phone the same question is a bottom sheet. */
export const Sheet: Story = {
  args: { kind: 'sheet' },
  play: async () => {
    const sheet = await within(document.body).findByRole('dialog', {
      name: 'Start the assigned agent now?',
    });
    await expect(within(sheet).getByRole('button', { name: 'Yes' })).toBeEnabled();
    await expect(within(sheet).getByRole('button', { name: 'No' })).toBeEnabled();
  },
};

/** While the start is sent both buttons wait. */
export const Starting: Story = {
  args: { busy: true },
  play: async () => {
    const dialog = within(document.body).getByRole('dialog');
    await expect(within(dialog).getByRole('button', { name: 'No' })).toBeDisabled();
    await expect(within(dialog).getByRole('button', { name: 'Starting…' })).toBeDisabled();
  },
};
