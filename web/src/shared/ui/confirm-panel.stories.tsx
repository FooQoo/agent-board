import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, userEvent, waitFor, within } from 'storybook/test';
import { ConfirmPanel } from './confirm-panel';

const meta = {
  title: 'Shared/UI/ConfirmPanel',
  component: ConfirmPanel,
  args: {
    message: 'The epic details and images of ACCEPTANCE are deleted too. This cannot be undone.',
    title: 'Delete this epic?',
    confirmLabel: 'Delete epic',
    cancelLabel: 'Cancel',
    busy: false,
    onConfirm: fn(),
    onCancel: fn(),
  },
} satisfies Meta<typeof ConfirmPanel>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {
  play: async ({ canvasElement, args }) => {
    const view = within(canvasElement);
    const confirm = view.getByRole('button', { name: 'Delete epic' });
    const cancel = view.getByRole('button', { name: 'Cancel' });
    await expect(confirm.offsetHeight).toBe(30);
    await expect(confirm.offsetWidth).toBe(cancel.offsetWidth);
    await userEvent.click(cancel);
    await expect(args.onCancel).toHaveBeenCalled();
  },
};

export const Failed: Story = { args: { error: 'A task still uses this epic.' } };

export const Busy: Story = { args: { busy: true } };

/** Above the board on the PC: no close button, the focus starts on Cancel, and a press outside does nothing. */
export const Dialog: Story = {
  args: {
    kind: 'dialog',
    title: 'Archive 2 cards?',
    message: 'The cards leave the board. They can be restored from the archive.',
    confirmLabel: 'Archive',
    note: 'Archived cards are kept for 30 days.',
  },
  play: async ({ canvasElement, args }) => {
    const screen = within(canvasElement.ownerDocument.body);
    const dialog = await screen.findByRole('dialog', { name: 'Archive 2 cards?' });
    await expect(dialog).toHaveAccessibleDescription(
      'The cards leave the board. They can be restored from the archive.',
    );
    await expect(screen.queryByRole('button', { name: 'Close' })).toBeNull();
    await waitFor(() => expect(screen.getByRole('button', { name: 'Cancel' })).toHaveFocus());
    await userEvent.click(screen.getByRole('button', { name: 'Archive' }));
    await expect(args.onConfirm).toHaveBeenCalled();
  },
};

/** A bottom sheet on a phone, with a close button; the confirm waits for a check. */
export const Sheet: Story = {
  args: {
    kind: 'sheet',
    title: 'Send to Todo?',
    closeLabel: 'Close',
    message: '2 cards go to Todo.',
    confirmLabel: 'Send',
    confirmVariant: 'default',
    confirmDisabled: true,
    busyLabel: 'Sending…',
  },
  globals: { viewport: { value: 'mobile1' } },
  play: async ({ canvasElement }) => {
    const screen = within(canvasElement.ownerDocument.body);
    await expect(await screen.findByRole('dialog', { name: 'Send to Todo?' })).toBeVisible();
    await expect(screen.getByRole('button', { name: 'Send' })).toBeDisabled();
  },
};
