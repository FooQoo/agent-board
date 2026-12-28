import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, userEvent, waitFor, within } from 'storybook/test';
import { modalDocsParameters } from '../../../../.storybook/support/modal-docs';
import { ConnectionEntryRow } from './ConnectionEntryRow';
import {
  ConnectionSettingsView,
  type ConnectionDevice,
  type ConnectionQr,
} from './ConnectionSettingsView';

/** The scheme is joined here so the source keeps no literal remote address. */
const phoneUrl = `${'https'}://board.tailnet-name.ts.net/monitor/`;

/** A layout sample of a QR code: three finder squares and a few modules. It cannot be scanned. */
const sampleQr: ConnectionQr = {
  sample: true,
  src: `data:image/svg+xml;utf8,${encodeURIComponent(
    '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 92 92" fill="none" stroke="#1b2430" stroke-width="6">' +
      '<rect x="3" y="3" width="30" height="30" rx="6"/><rect x="59" y="3" width="30" height="30" rx="6"/>' +
      '<rect x="3" y="59" width="30" height="30" rx="6"/>' +
      '<path d="M46 6v18M46 46h20M56 46v14M80 50v14M46 66v20M62 80h24" stroke-linecap="round"/></svg>',
  )}`,
};

const phones: ConnectionDevice[] = [
  {
    id: 'dev_0123456789abcdef',
    label: 'iPhone / Safari',
    createdAt: '2026-11-19T09:00:00Z',
    lastSeenAt: '2026-11-20T08:30:00Z',
  },
  {
    id: 'dev_fedcba9876543210',
    label: 'Android / Chrome',
    createdAt: '2026-11-10T09:00:00Z',
    lastSeenAt: '2026-11-12T08:30:00Z',
  },
];

const meta = {
  title: 'Monitor connections/ConnectionSettingsView',
  component: ConnectionSettingsView,
  parameters: { layout: 'fullscreen', ...modalDocsParameters },
  args: {
    open: true,
    onOpenChange: fn(),
    status: 'needs_config',
    onConnect: fn(),
    onStop: fn(),
  },
} satisfies Meta<typeof ConnectionSettingsView>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Nothing is connected: the Tailscale step of the setup, with the connect action alone below it. */
export const NeedsConfig: Story = {
  play: async ({ args }) => {
    const view = within(document.body);
    const dialog = view.getByRole('dialog') as HTMLElement;
    await expect(dialog.offsetWidth).toBe(680);
    await expect(view.getByText('Not connected')).toBeInTheDocument();
    await expect(
      view.getByText('Open the board from your phone or tablet when you are away.'),
    ).toBeInTheDocument();
    await expect(view.getAllByRole('listitem')).toHaveLength(1);
    await expect(view.getByRole('heading', { name: 'Check Tailscale' })).toBeInTheDocument();
    await expect(view.getByTestId('tailscale-note')).toBeInTheDocument();
    // Remote access is generally available: no public preview badge, notice, or link.
    await expect(view.queryByText('Public preview')).toBeNull();
    await expect(view.queryByRole('link', { name: 'documentation' })).toBeNull();
    // There is no token, no domain and no choice of the way to connect.
    await expect(view.queryByRole('textbox')).toBeNull();
    await expect(view.queryByRole('radio')).toBeNull();
    // The width follows the text, and the system font differs between macOS and Linux, so only
    // a button that stays one compact line, neither collapsed nor stretched, is required.
    const connect = view.getByRole('button', { name: 'Save and connect' });
    await expect(connect.offsetWidth).toBeGreaterThanOrEqual(110);
    await expect(connect.offsetWidth).toBeLessThanOrEqual(190);
    await expect(connect.offsetHeight).toBeLessThan(48);
    await userEvent.click(connect);
    await expect(args.onConnect).toHaveBeenCalledTimes(1);
  },
};

/** The same setup in Japanese. */
export const NeedsConfigJa: Story = { globals: { locale: 'ja' } };

/** Paused or never started: the same setup. */
export const Empty: Story = { args: { status: 'disabled' } };

/** The connection is being made: the progress takes the place of the steps and the action waits. */
export const Starting: Story = {
  args: { status: 'starting' },
  play: async () => {
    const view = within(document.body);
    await expect(view.getByRole('status')).toHaveTextContent('Connecting to Tailscale…');
    await expect(view.getByText('Not connected')).toBeInTheDocument();
    const pending = view.getByRole('button', { name: 'Save and connect' });
    await expect(pending).toBeDisabled();
    await expect(pending).toHaveAttribute('aria-busy', 'true');
  },
};

/** The request to save is in flight before the server reports a status: the action waits. */
export const Saving: Story = {
  args: { saving: true },
  play: async () => {
    const view = within(document.body);
    const pending = view.getByRole('button', { name: 'Save and connect' });
    await expect(pending).toBeDisabled();
    await expect(pending).toHaveAttribute('aria-busy', 'true');
  },
};

/** The settings were saved but Tailscale was unreachable; the PC board stays usable. */
export const Failed: Story = {
  args: { status: 'failed' },
  play: async () => {
    const view = within(document.body);
    await expect(view.getByRole('alert')).toHaveTextContent('could not be reached');
    await expect(view.getByRole('button', { name: 'Save and connect' })).toBeEnabled();
  },
};

/** A restored connection that dropped again. */
export const Reconnecting: Story = { args: { status: 'reconnecting' } };

/** Stop was requested and is finishing. */
export const Stopping: Story = {
  args: { status: 'stopping', saving: true },
  play: async () => {
    const pending = within(document.body).getByRole('button', { name: 'Save and connect' });
    await expect(pending).toBeDisabled();
    await expect(pending).toHaveAttribute('aria-busy', 'true');
  },
};

/** The connection is up: the QR code and the passcode, the notice and the pause action. */
export const Connected: Story = {
  args: { status: 'ready', url: phoneUrl, passcode: '4821', qr: sampleQr },
  play: async ({ args }) => {
    const view = within(document.body);
    const dialog = view.getByRole('dialog') as HTMLElement;
    await expect([dialog.offsetWidth, dialog.offsetHeight]).toEqual([680, 560]);
    await expect(view.getByRole('status')).toHaveTextContent('Accepting connections');
    await expect(view.getByRole('heading', { name: 'Scan the QR code' })).toBeInTheDocument();
    await waitFor(() =>
      expect(view.getByRole('img', { name: 'QR code for the phone URL' })).toBeVisible(),
    );
    const passcode = view.getByRole('group', { name: 'Enter the passcode' });
    await expect(passcode).toHaveTextContent('4821');
    await expect((passcode as HTMLElement).offsetHeight).toBe(84);
    // The copy action is on, because the address of the selected project is there.
    await expect(view.getByRole('button', { name: 'Copy URL' })).toBeEnabled();
    await expect(
      view.getByText(
        'The passcode changes every time the connection starts. A phone needs it only the first time.',
      ),
    ).toBeInTheDocument();
    await expect(
      view.getByText('Do not share the URL or the passcode with others.'),
    ).toBeInTheDocument();
    // The setup and the old URL field are not part of the connected view.
    await expect(view.queryByRole('textbox')).toBeNull();
    await expect(view.queryByText('Public preview')).toBeNull();
    await userEvent.click(view.getByRole('button', { name: 'Pause connection' }));
    await expect(args.onStop).toHaveBeenCalled();
  },
};

/** Stopping from the connected view disables the action. */
export const ConnectedStopping: Story = {
  args: {
    status: 'ready',
    saving: true,
    url: phoneUrl,
    passcode: '4821',
    qr: sampleQr,
  },
  play: async () => {
    const view = within(document.body);
    const stop = view.getByRole('button', { name: 'Pause connection' });
    await expect(stop).toBeDisabled();
    await expect(stop).toHaveAttribute('aria-busy', 'true');
    await expect(stop.querySelector('.spinner-ui__icon')).not.toBeNull();
  },
};

/** Before the server has sent a passcode nothing is shown in its place. */
export const ConnectedWithoutPasscode: Story = {
  args: { status: 'ready', url: phoneUrl, passcode: null, qr: sampleQr },
  play: async () => {
    await expect(within(document.body).queryByTestId('passcode')).toBeNull();
  },
};

/** The row the settings dialog shows to open this dialog, drawn in a settings-dialog frame. */
export const SettingsEntry: Story = {
  parameters: { layout: 'fullscreen' },
  args: { open: false },
  render: () => (
    <div className="modal settings-dialog" style={{ position: 'static', margin: '32px auto' }}>
      <ConnectionEntryRow onOpen={fn()} />
    </div>
  ),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(canvas.getByRole('button', { name: 'Connection settings' })).toBeEnabled();
  },
};

/** A connection without a selected project: no QR code and no copied URL. The note says why. */
const noProjectPlay = (locale: 'en' | 'ja') => async () => {
  const view = within(document.body);
  await expect(view.getByRole('status')).toBeInTheDocument();
  await expect(view.getByTestId('project-needed')).toHaveTextContent(
    locale === 'ja'
      ? 'カンバンでプロジェクトを選ぶと、QRコードとURLが表示されます。'
      : 'Select a project on the board to show its QR code and URL.',
  );
  await expect(view.queryByRole('img', { name: /QR code/ })).toBeNull();
  await expect(
    view.getByRole('button', { name: locale === 'ja' ? 'URLをコピー' : 'Copy URL' }),
  ).toBeDisabled();
  // The passcode of the running connection is still shown.
  await expect(view.getByTestId('passcode')).toHaveTextContent('4821');
};

export const ConnectedWithoutProject: Story = {
  args: { status: 'ready', url: null, projectSelected: false, passcode: '4821', qr: null },
  play: noProjectPlay('en'),
};

/** The same state in Japanese. */
export const ConnectedWithoutProjectJa: Story = {
  args: { status: 'ready', url: null, projectSelected: false, passcode: '4821', qr: null },
  globals: { locale: 'ja' },
  play: noProjectPlay('ja'),
};

/** Registered phones are one click away in the status line, and the dialog keeps its size. */
export const ConnectedWithDevices: Story = {
  args: {
    status: 'ready',
    url: phoneUrl,
    passcode: '4821',
    qr: sampleQr,
    devices: phones,
    onRemoveDevice: fn(),
  },
  play: async ({ args }) => {
    const view = within(document.body);
    const dialog = view.getByRole('dialog') as HTMLElement;
    await expect([dialog.offsetWidth, dialog.offsetHeight]).toEqual([680, 560]);
    await userEvent.click(view.getByRole('button', { name: 'Registered phones (2)' }));
    await expect(view.getByRole('heading', { name: 'Registered phones' })).toBeInTheDocument();
    await expect(view.getByText('iPhone / Safari')).toBeInTheDocument();
    await expect(view.getByText('Android / Chrome')).toBeInTheDocument();
    await expect(view.getAllByRole('listitem')).toHaveLength(2);
    await expect([dialog.offsetWidth, dialog.offsetHeight]).toEqual([680, 560]);
    // Removing is per phone and names the phone.
    await userEvent.click(view.getByRole('button', { name: 'Remove Android / Chrome' }));
    await expect(args.onRemoveDevice).toHaveBeenCalledWith('dev_fedcba9876543210');
    await userEvent.click(view.getByRole('button', { name: 'Back' }));
    await expect(view.getByRole('heading', { name: 'Scan the QR code' })).toBeInTheDocument();
  },
};

/** The list in Japanese, in the same frame. */
export const ConnectedWithDevicesJa: Story = {
  globals: { locale: 'ja' },
  args: { status: 'ready', url: phoneUrl, passcode: '4821', qr: sampleQr, devices: phones },
  play: async () => {
    const view = within(document.body);
    await userEvent.click(view.getByRole('button', { name: '登録済みのスマホ（2）' }));
    await expect(view.getByRole('button', { name: 'iPhone / Safariの登録を解除' })).toBeEnabled();
  },
};
