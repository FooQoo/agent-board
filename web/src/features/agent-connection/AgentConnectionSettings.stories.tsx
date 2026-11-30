import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, userEvent, within } from 'storybook/test';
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
    roles: { planning: false, execution: true },
    tool: 'claude-code',
    isPlanningDefault: true,
    isExecutionDefault: true,
    archivedAt: null,
    connection: null,
  },
  {
    id: 'A-2',
    name: 'Builder',
    roles: { planning: false, execution: true },
    tool: 'codex',
    isPlanningDefault: false,
    isExecutionDefault: false,
    archivedAt: null,
    connection: { id: 'C-1' },
  },
];

/** A provider the user registered in `providers.json`; the board names none itself. */
const providers = [
  {
    id: 'example-agent',
    label: 'Example Agent',
    tool: 'external:example-agent',
    autoApproveArgs: [],
  },
  {
    id: 'risky-agent',
    label: 'Risky Agent',
    tool: 'external:risky-agent',
    autoApproveArgs: ['--yolo'],
  },
];

/** Answers the request the dialog makes, and puts the real `fetch` back after the Story. */
function serveList(list: readonly object[]) {
  const original = globalThis.fetch;
  globalThis.fetch = async (input, init) => {
    const request = new Request(input, init);
    const { pathname } = new URL(request.url);
    if (request.method === 'GET' && pathname === '/api/projects/project-a/agents') {
      return Response.json({ agents: list });
    }
    if (request.method === 'GET' && pathname === '/api/providers') {
      return Response.json({ providers });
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

function serveAgents() {
  return serveList(agents);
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

/**
 * An agent that runs with a registered external provider shows the provider's label, and the
 * tool picker of its form lists the provider next to Codex and Claude Code.
 */
export const ExternalProvider: StoryObj<typeof meta> = {
  args: { kind: 'dialog' },
  beforeEach: () =>
    serveList([
      ...agents,
      {
        id: 'A-3',
        name: 'Explorer',
        roles: { planning: false, execution: true },
        tool: 'external:example-agent',
        isPlanningDefault: false,
        isExecutionDefault: false,
        archivedAt: null,
        connection: null,
      },
    ]),
  play: async ({ canvasElement }) => {
    const body = within(canvasElement.ownerDocument.body);
    const dialog = within(await body.findByRole('dialog'));
    expect(await dialog.findAllByText(/Example Agent/)).not.toHaveLength(0);
    // A registration with an argument that approves everything is warned about, and the
    // terms of a provider are the user's own business with it.
    expect(await dialog.findByRole('alert')).toHaveTextContent(/Risky Agent.*--yolo/);
    expect(dialog.getByText(/between you and that provider/)).toBeInTheDocument();
    const edits = await dialog.findAllByRole('button', { name: /^(Edit|編集)$/ });
    const edit = edits[2];
    if (!edit) throw new Error('the third agent has no Edit button');
    await userEvent.click(edit);
    const options = await dialog.findAllByRole('option');
    expect(options.map((option) => option.textContent)).toContain('Example Agent');
  },
};
