import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, userEvent, within } from 'storybook/test';
import { OrchestratorList } from './OrchestratorList';
import { OrchestratorRequestHost } from './OrchestratorRequests';

const meta = {
  title: 'Features/Orchestrators/Orchestrator requests',
  component: OrchestratorRequestHost,
  parameters: { layout: 'fullscreen' },
  args: { projectId: 'project-a' },
} satisfies Meta<typeof OrchestratorRequestHost>;
export default meta;

const request = {
  id: 'Q-7',
  tool: 'claude-code',
  workingFolder: '/work/shop-app',
  sessionLabel: 'claude-code 4242 ab12',
  phrase: 'amber-birch-cedar',
  createdAt: new Date(Date.now() - 2 * 60000).toISOString(),
  expiresAt: new Date(Date.now() + 8 * 60000).toISOString(),
};

const connection = {
  id: 'C-1',
  tool: 'codex',
  workingFolder: '/work/shop-app',
  sessionLabel: 'codex 5150 cd34',
  approvedVia: 'phone',
  approvedAt: '2026-11-30T09:00:00Z',
  lastActivityAt: '2026-11-30T09:30:00Z',
};

/** Serves the project's orchestrator routes, and puts the real `fetch` back after the Story. */
function serve(state: { requests: unknown[]; connections: unknown[] }) {
  const original = globalThis.fetch;
  globalThis.fetch = async (input, init) => {
    const call = new Request(input, init);
    const { pathname } = new URL(call.url);
    const base = '/api/projects/project-a/orchestrators';
    if (call.method === 'GET' && pathname === `${base}/requests`)
      return Response.json({ requests: state.requests });
    if (call.method === 'GET' && pathname === base)
      return Response.json({ orchestrators: state.connections });
    if (call.method === 'POST' && pathname.startsWith(`${base}/requests/`))
      return Response.json({ ok: true });
    if (call.method === 'DELETE' && pathname.startsWith(`${base}/`))
      return Response.json({ revoked: {} });
    return original(input, init);
  };
  return () => {
    globalThis.fetch = original;
  };
}

/** The decision card on a phone: what asks, where it runs, and two equal, large buttons. */
export const Phone: StoryObj<typeof meta> = {
  parameters: { viewport: { defaultViewport: 'mobile' } },
  beforeEach: () => serve({ requests: [request], connections: [] }),
  play: async ({ canvasElement }) => {
    const card = within(canvasElement);
    expect(await card.findByText('amber-birch-cedar')).toBeInTheDocument();
    expect(card.getByText('/work/shop-app')).toBeInTheDocument();
    expect(card.getByText('claude-code 4242 ab12')).toBeInTheDocument();
    await userEvent.click(card.getByRole('button', { name: /^(Approve|許可する)$/ }));
    await expect(card.queryByText('amber-birch-cedar')).toBeNull();
  },
};

/** The same card at the corner of the PC board. */
export const Desktop: StoryObj<typeof meta> = {
  beforeEach: () => serve({ requests: [request], connections: [] }),
};

export const Connections: StoryObj<typeof OrchestratorList> = {
  render: () => <OrchestratorList projectId="project-a" />,
  beforeEach: () => serve({ requests: [], connections: [connection] }),
  play: async ({ canvasElement }) => {
    const list = within(canvasElement);
    expect(await list.findByText('codex 5150 cd34')).toBeInTheDocument();
    expect(list.getByText('orchestrator')).toBeInTheDocument();
    await userEvent.click(list.getByRole('button', { name: /^(Revoke|失効させる)$/ }));
    await expect(list.queryByText('codex 5150 cd34')).toBeNull();
  },
};
