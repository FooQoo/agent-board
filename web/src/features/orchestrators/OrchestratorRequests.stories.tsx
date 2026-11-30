import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, userEvent, waitFor, within } from 'storybook/test';
import { OrchestratorList } from './OrchestratorList';

const meta = {
  title: 'Features/Orchestrators/Orchestrator requests',
  component: OrchestratorList,
  parameters: { layout: 'fullscreen' },
  args: { projectId: 'project-a' },
} satisfies Meta<typeof OrchestratorList>;
export default meta;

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
    if (call.method === 'DELETE' && pathname.startsWith(`${base}/`)) {
      state.connections = [];
      return Response.json({ revoked: {} });
    }
    return original(input, init);
  };
  return () => {
    globalThis.fetch = original;
  };
}

export const Connections: StoryObj<typeof meta> = {
  beforeEach: () => serve({ requests: [], connections: [connection] }),
  play: async ({ canvasElement }) => {
    const list = within(canvasElement);
    expect(await list.findByText('codex 5150 cd34')).toBeInTheDocument();
    expect(list.getByText('orchestrator')).toBeInTheDocument();
    await userEvent.click(list.getByRole('button', { name: /^(Revoke|失効させる)$/ }));
    await waitFor(() => expect(list.queryByText('codex 5150 cd34')).toBeNull());
  },
};
