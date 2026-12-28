import { useRef, useState } from 'react';
import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, userEvent, waitFor, within } from 'storybook/test';
import { modalDocsParameters } from '../../../.storybook/support/modal-docs';
import {
  requestNotificationDialog,
  onNotificationDialogRequest,
  NotificationEntryRow,
} from '@/features/notifications';
import { PhoneSettings } from './PhoneSettings';

const meta = {
  title: 'App/Mobile/Phone settings',
  component: PhoneSettings,
  parameters: {
    layout: 'fullscreen',
    viewport: { defaultViewport: 'mobile' },
    ...modalDocsParameters,
  },
} satisfies Meta<typeof PhoneSettings>;
export default meta;

/** The header's side of the slot: a settings button, and the state that opens the dialog. */
function Header(args: { open: boolean; notification?: boolean }) {
  const [open, setOpen] = useState(args.open);
  const button = useRef<HTMLButtonElement>(null);
  return (
    <>
      <button type="button" ref={button} onClick={() => setOpen(true)}>
        Settings button
      </button>
      <PhoneSettings
        open={open}
        onOpenChange={setOpen}
        restoreFocusRef={button}
        notificationRow={
          args.notification ? (
            <NotificationEntryRow
              onOpen={() => {
                setOpen(false);
                requestNotificationDialog();
              }}
            />
          ) : undefined
        }
      />
    </>
  );
}

/** The phone screen's settings: language and theme, with no guide to start. */
export const Default: StoryObj<typeof meta> = {
  args: { open: true, onOpenChange: () => {}, restoreFocusRef: { current: null } },
  render: (args) => <Header open={args.open} />,
  play: async ({ canvasElement }) => {
    const body = within(canvasElement.ownerDocument.body);
    const dialog = await body.findByRole('dialog');
    await expect(within(dialog).queryByRole('button', { name: /Try it|試してみる/ })).toBeNull();
  },
};

/**
 * The notifications row below language and theme. Choosing it closes the settings and
 * asks for the dialog, which holds the notification choices and, on the Home Screen app, the
 * control that turns notifications on.
 */
export const WithNotificationEntry: StoryObj<typeof meta> = {
  args: { open: true, onOpenChange: () => {}, restoreFocusRef: { current: null } },
  render: (args) => <Header open={args.open} notification />,
  play: async ({ canvasElement }) => {
    const body = within(canvasElement.ownerDocument.body);
    const dialog = await body.findByRole('dialog');
    // The settings no longer list the notification choices themselves.
    await expect(within(dialog).queryByRole('checkbox')).toBeNull();
    let requested = 0;
    const stop = onNotificationDialogRequest(() => {
      requested += 1;
    });
    try {
      await userEvent.click(within(dialog).getByRole('button', { name: 'Notification settings' }));
      await waitFor(() => expect(body.queryByRole('dialog')).toBeNull());
      expect(requested).toBe(1);
    } finally {
      stop();
    }
  },
};
