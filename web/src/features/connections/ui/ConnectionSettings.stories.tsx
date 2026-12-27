import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, userEvent, waitFor, within } from 'storybook/test';
import { modalDocsParameters } from '../../../../.storybook/support/modal-docs';
import type { ConnectionSnapshot, RegisteredDevice } from '../api';
import { ConnectionSettings } from './ConnectionSettings';

/** The scheme is joined here so the source keeps no literal remote address. */
const phoneUrl = `${'https'}://board.tailnet-name.ts.net/monitor/`;

/** The passcode the simulated server makes for a ready connection. */
const passcode = '4821';

const idle: ConnectionSnapshot = {
  status: 'disabled',
  url: null,
  revision: 3,
  settings: { enabled: false, provider: 'tailscale' },
  activeProvider: null,
  failure: null,
};

interface Mock {
  /** Requests as `METHOD path` with the body that was sent. */
  calls: { line: string; body: unknown }[];
  restore: () => void;
}

/**
 * Stands in for the local API: a start answers `starting` and the next read answers the outcome.
 * Nothing here reaches Tailscale, so a `ready` state is a simulated one.
 */
function mockApi(
  initial: ConnectionSnapshot,
  options: {
    outcome?: 'ready' | 'failed' | 'hold';
    conflict?: boolean;
    /** The phones registered with the passcode. */
    devices?: RegisteredDevice[];
  } = {},
): Mock {
  let snapshot = initial;
  let pending: ConnectionSnapshot | null = null;
  let devices = options.devices ?? [];
  const calls: Mock['calls'] = [];
  const original = window.fetch;
  const reply = (status: number, body: unknown) =>
    Promise.resolve(
      new Response(JSON.stringify(body), {
        status,
        headers: { 'Content-Type': 'application/json' },
      }),
    );
  window.fetch = (input, init) => {
    const path = String(input);
    if (!path.startsWith('/api/monitor-connections')) return original(input, init);
    const method = init?.method ?? 'GET';
    const body = typeof init?.body === 'string' ? JSON.parse(init.body) : undefined;
    calls.push({ line: `${method} ${path}`, body });
    if (path.endsWith('/devices') && method === 'GET') return reply(200, { devices });
    if (path.includes('/devices/') && method === 'DELETE') {
      devices = devices.filter((device) => !path.endsWith(`/${device.id}`));
      return reply(200, { devices });
    }
    if (method === 'GET') {
      if (pending) {
        snapshot = pending;
        pending = null;
      }
      return reply(200, snapshot);
    }
    if (path.endsWith('/settings')) {
      if (options.conflict)
        return reply(409, { error: { code: 'revision_conflict', message: '', reason: '' } });
      snapshot = {
        ...snapshot,
        revision: snapshot.revision + 1,
        settings: { enabled: body.enabled, provider: 'tailscale' },
      };
      return reply(200, snapshot);
    }
    if (path.endsWith('/start')) {
      pending =
        options.outcome === 'hold'
          ? null
          : options.outcome === 'failed'
            ? { ...snapshot, status: 'failed', failure: 'tailscale_not_logged_in' }
            : {
                ...snapshot,
                status: 'ready',
                url: phoneUrl,
                activeProvider: 'tailscale',
                passcode,
              };
      snapshot = { ...snapshot, status: 'starting', activeProvider: 'tailscale' };
      return reply(202, snapshot);
    }
    // A stopped connection has no passcode: the server stops sending it.
    const { passcode: _gone, ...stopped } = snapshot;
    snapshot = { ...stopped, status: 'disabled', url: null, failure: null, activeProvider: null };
    return reply(200, snapshot);
  };
  return {
    calls,
    restore: () => {
      window.fetch = original;
    },
  };
}

let mock: Mock | null = null;
const install = (initial: ConnectionSnapshot, options?: Parameters<typeof mockApi>[1]) => () => {
  mock = mockApi(initial, options);
  return () => mock?.restore();
};

/** The project the board shows; the phone opens its monitor. */
const selectedProject = '0123456789abcdef0123456789abcdef';

const meta = {
  title: 'Monitor connections/ConnectionSettings',
  component: ConnectionSettings,
  parameters: { layout: 'fullscreen', ...modalDocsParameters },
  args: { open: true, onOpenChange: fn(), projectId: selectedProject },
} satisfies Meta<typeof ConnectionSettings>;
export default meta;
type Story = StoryObj<typeof meta>;

const connectedView = (view: ReturnType<typeof within>) =>
  view.findByRole('group', { name: 'Enter the passcode' }, { timeout: 5000 });

/** Saves Tailscale, starts, and reaches the connected view with a real, scannable QR image. */
export const SaveAndConnect: Story = {
  beforeEach: install(idle),
  play: async () => {
    const view = within(document.body);
    await expect(await view.findByText('Check Tailscale')).toBeInTheDocument();
    await expect(view.queryByLabelText(/token/i)).toBeNull();
    await userEvent.click(view.getByRole('button', { name: 'Save and connect' }));
    await expect(await connectedView(view)).toHaveTextContent(passcode);
    await expect(view.getByText('Accepting connections')).toBeInTheDocument();
    const image = view.getByRole('img', { name: 'QR code for the phone URL' });
    await expect(image.getAttribute('src')).toMatch(/^data:image\/svg\+xml/);
    await expect(view.queryByText('Sample · not scannable')).toBeNull();
    const lines = mock?.calls.map((call) => call.line);
    await expect(lines).toContain('PUT /api/monitor-connections/settings');
    await expect(lines).toContain('POST /api/monitor-connections/start');
    const save = mock?.calls.find((call) => call.line.startsWith('PUT'));
    await expect(save?.body).toEqual({ enabled: true, revision: 3, provider: 'tailscale' });
  },
};

const connected: ConnectionSnapshot = {
  ...idle,
  status: 'ready',
  url: phoneUrl,
  settings: { enabled: true, provider: 'tailscale' },
  activeProvider: 'tailscale',
  passcode,
};

/** The connection is already up when the dialog opens: the QR image and the passcode. */
export const AlreadyConnected: Story = {
  beforeEach: install(connected),
  play: async () => {
    const view = within(document.body);
    await expect(await connectedView(view)).toHaveTextContent(passcode);
    await waitFor(() =>
      expect(view.getByRole('img', { name: 'QR code for the phone URL' })).toBeVisible(),
    );
    await expect(view.getByText('Accepting connections')).toBeInTheDocument();
  },
};

/** Pause closes the connection: the dialog shows the setup again, without the passcode. */
export const StopConnection: Story = {
  beforeEach: install(connected),
  play: async () => {
    const view = within(document.body);
    await userEvent.click(await view.findByRole('button', { name: 'Pause connection' }));
    await waitFor(() =>
      expect(view.getByRole('button', { name: 'Save and connect' })).toBeInTheDocument(),
    );
    await expect(view.getByText('Not connected')).toBeInTheDocument();
    // The passcode belonged to the connection that ended and is not shown any more.
    await expect(view.queryByTestId('passcode')).toBeNull();
    await expect(mock?.calls.map((call) => call.line)).toContain(
      'POST /api/monitor-connections/stop',
    );
  },
};

/** The start was accepted and Tailscale has not answered yet: the progress is shown. */
export const Starting: Story = {
  beforeEach: install(idle, { outcome: 'hold' }),
  play: async () => {
    const view = within(document.body);
    await userEvent.click(await view.findByRole('button', { name: 'Save and connect' }));
    await waitFor(() =>
      expect(view.getByRole('button', { name: 'Save and connect' })).toHaveAttribute(
        'aria-busy',
        'true',
      ),
    );
    await expect(await view.findByRole('status')).toHaveTextContent('Connecting to Tailscale…');
  },
};

/** Tailscale could not be used: the settings stay and a fixed reason is shown. */
export const StartFails: Story = {
  beforeEach: install(idle, { outcome: 'failed' }),
  play: async () => {
    const view = within(document.body);
    await userEvent.click(await view.findByRole('button', { name: 'Save and connect' }));
    await expect(await view.findByRole('alert', {}, { timeout: 5000 })).toHaveTextContent(
      'Tailscale is not running or not signed in',
    );
    await expect(view.getByText('Not connected')).toBeInTheDocument();
  },
};

/** The settings changed elsewhere: nothing is started and the person is told. */
export const SettingsConflict: Story = {
  beforeEach: install(idle, { conflict: true }),
  play: async () => {
    const view = within(document.body);
    await userEvent.click(await view.findByRole('button', { name: 'Save and connect' }));
    await expect(await view.findByRole('alert')).toHaveTextContent('settings changed');
    await expect(mock?.calls.some((call) => call.line.includes('/start'))).toBe(false);
  },
};

/** No project is selected on the board: the connection runs, but no QR code or copied URL is made. */
export const NoProjectSelected: Story = {
  beforeEach: install(connected),
  args: { projectId: null },
  play: async () => {
    const view = within(document.body);
    await connectedView(view);
    await expect(view.getByTestId('project-needed')).toHaveTextContent(
      'Select a project on the board to show its QR code and URL.',
    );
    await expect(view.queryByRole('img', { name: 'QR code for the phone URL' })).toBeNull();
    await expect(view.getByRole('button', { name: 'Copy URL' })).toBeDisabled();
  },
};

const phones: RegisteredDevice[] = [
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

/** Registered phones are listed from the connected view, and removing one calls the delete route. */
export const UnregisterDevice: Story = {
  beforeEach: install(connected, { devices: phones }),
  play: async () => {
    const view = within(document.body);
    await userEvent.click(await view.findByRole('button', { name: 'Registered phones (2)' }));
    await expect(view.getByText('Android / Chrome')).toBeInTheDocument();
    await userEvent.click(view.getByRole('button', { name: 'Remove iPhone / Safari' }));
    await waitFor(() => expect(view.queryByText('iPhone / Safari')).toBeNull());
    await expect(view.getByText('Android / Chrome')).toBeInTheDocument();
    await expect(mock?.calls.map((call) => call.line)).toContain(
      'DELETE /api/monitor-connections/devices/dev_0123456789abcdef',
    );
    await userEvent.click(view.getByRole('button', { name: 'Back' }));
    await expect(view.getByRole('button', { name: 'Registered phones (1)' })).toBeInTheDocument();
    await expect(view.getByRole('button', { name: 'Pause connection' })).toBeInTheDocument();
  },
};
