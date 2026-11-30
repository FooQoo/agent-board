import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, within } from 'storybook/test';
import { modalDocsParameters } from '../../../.storybook/support/modal-docs';
import { AgentConnectionSettings } from './AgentConnectionSettings';

const meta = {
  title: 'Features/Agent connection/Agent connection settings',
  component: AgentConnectionSettings,
  parameters: { layout: 'fullscreen', ...modalDocsParameters },
  args: { projectId: 'project-a', onOpenChange: () => {} },
} satisfies Meta<typeof AgentConnectionSettings>;
export default meta;

const agents = [
  {
    id: 'A-1',
    name: 'Reviewer',
    role: 'Reviews pull requests',
    tool: 'claude-code',
    isDefault: true,
    archivedAt: null,
    connection: null,
  },
  {
    id: 'A-2',
    name: 'Builder',
    role: 'Implements cards',
    tool: 'codex',
    isDefault: false,
    archivedAt: null,
    connection: { id: 'C-1' },
  },
];

/** Answers the request the dialog makes, and puts the real `fetch` back after the Story. */
function serveAgents() {
  const original = globalThis.fetch;
  globalThis.fetch = async (input, init) => {
    const request = new Request(input, init);
    const { pathname } = new URL(request.url);
    if (request.method === 'GET' && pathname === '/api/projects/project-a/agents') {
      return Response.json({ agents });
    }
    if (request.method === 'GET' && pathname === '/api/projects/project-a/orchestrators') {
      return Response.json({ orchestrators: [] });
    }
    return original(input, init);
  };
  return () => {
    globalThis.fetch = original;
  };
}

/**
 * The phone sheet, opened over the remote entrance: the agents with their state, and Edit as
 * the only action of a row.
 */
export const Phone: StoryObj<typeof meta> = {
  args: { kind: 'sheet' },
  parameters: { viewport: { defaultViewport: 'mobile' } },
  beforeEach: serveAgents,
  play: async ({ canvasElement }) => {
    const body = within(canvasElement.ownerDocument.body);
    const dialog = await body.findByRole('dialog');
    const sheet = within(dialog);
    expect(await sheet.findByText('Builder')).toBeInTheDocument();
    expect(await sheet.findAllByRole('button', { name: /^(Edit|編集)$/ })).toHaveLength(2);
    expect(sheet.queryByRole('button', { name: /^(Connect|接続)$/ })).toBeNull();
  },
};

/** The same dialog on the PC board. */
export const Desktop: StoryObj<typeof meta> = {
  args: { kind: 'dialog' },
  beforeEach: serveAgents,
};
