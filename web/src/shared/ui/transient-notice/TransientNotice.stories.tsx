import { useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, userEvent, waitFor, within } from 'storybook/test';
import { Drawer } from '../drawer';
import { TransientNotice } from './TransientNotice';

const meta = {
  title: 'Shared/UI/TransientNotice',
  component: TransientNotice,
  args: {
    message: 'Another change moved this task to Doing. It stays there.',
    onDismiss: () => {},
    durationMs: 3_600_000,
  },
} satisfies Meta<typeof TransientNotice>;

export default meta;
type Story = StoryObj<typeof meta>;

/**
 * The notice is rendered at the body, so it is outside the Story's canvas. It reads as a status
 * and dismisses when clicked or tapped, with no separate close button.
 */
export const Default: Story = {
  play: async () => {
    const notice = within(document.body).getByRole('status');
    await expect(notice).toHaveTextContent('Another change moved this task to Doing');
    const buttons = within(notice).getAllByRole('button');
    await expect(buttons).toHaveLength(1);
    const button = buttons[0];
    if (!button) throw new Error('Expected a dismiss button');
    await expect(button).toHaveAccessibleName(
      'Another change moved this task to Doing. It stays there. — Tap to dismiss',
    );
    await expect(button).toBeEnabled();
  },
};

/** A success has the check icon. */
export const Success: Story = {
  args: { message: 'The task was moved to Done.', tone: 'success' },
  play: async () => {
    await expect(within(document.body).getByRole('status')).toHaveAttribute('data-tone', 'success');
  },
};

/** A plain information has the info icon. */
export const Info: Story = {
  args: { message: 'The board was updated by another change.', tone: 'info' },
};

/** The Japanese text, in the light theme. */
export const Japanese: Story = {
  args: { message: 'タスクを移動できませんでした。元の列のままです。' },
  globals: { locale: 'ja', mode: 'light' },
};

/** The Japanese text and tap-to-dismiss label, in the dark theme. */
export const JapaneseDark: Story = {
  args: { message: 'タスクを移動できませんでした。元の列のままです。' },
  globals: { locale: 'ja', mode: 'dark' },
  play: async () => {
    await expect(
      within(document.body).getByRole('button', {
        name: 'タスクを移動できませんでした。元の列のままです。（タップして閉じる）',
      }),
    ).toBeEnabled();
  },
};

/** On a phone the notice sits at the top center, 28px below the safe area, and closes when tapped. */
export const Phone: Story = {
  globals: { width: 'phone-390' },
};

/** The narrowest phone, in Japanese and in the dark theme. */
export const Phone320JapaneseDark: Story = {
  args: { message: 'タスクを移動できませんでした。元の列のままです。' },
  globals: { locale: 'ja', mode: 'dark', width: 'phone-320' },
};

/** Above an open phone sheet the notice stays clickable and dismisses without closing the sheet. */
export const AboveOpenSheet: Story = {
  globals: { width: 'phone-390' },
  parameters: { storyFrame: 'monitor' },
  render: () => {
    const [sheetOpen, setSheetOpen] = useState(true);
    const [message, setMessage] = useState<string | null>('Assigned to Codex');
    return (
      <>
        <Drawer open={sheetOpen} onOpenChange={setSheetOpen} identity="#42" title="Card details">
          <p>Sheet content</p>
        </Drawer>
        <TransientNotice
          message={message}
          tone="success"
          onDismiss={() => setMessage(null)}
          durationMs={3_600_000}
        />
      </>
    );
  },
  play: async () => {
    const dialog = within(document.body).getByRole('dialog', { name: 'Card details' });
    await expect(dialog).toBeInTheDocument();
    const notice = within(document.body).getByRole('status', { hidden: true });
    await expect(getComputedStyle(notice).zIndex).toBe('1000');
    await expect(getComputedStyle(notice).pointerEvents).toBe('auto');
    const button = within(notice).getByRole('button', { hidden: true });
    await userEvent.click(button);
    await waitFor(() =>
      expect(within(document.body).queryByRole('status', { hidden: true })).toBeNull(),
    );
    await expect(dialog).toBeInTheDocument();
  },
};

/** Without a message nothing is drawn. */
export const Hidden: Story = {
  args: { message: null },
  play: async () => {
    await expect(within(document.body).queryByRole('status')).toBeNull();
  },
};
