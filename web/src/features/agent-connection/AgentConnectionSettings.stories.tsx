import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, userEvent, waitFor, within } from 'storybook/test';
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
    roles: { planning: true, execution: true },
    tool: 'claude-code',
    maxSessions: 3,
    archivedAt: null,
    connection: null,
  },
  {
    id: 'A-2',
    name: 'Builder',
    roles: { planning: false, execution: true },
    tool: 'codex',
    maxSessions: 3,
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
    if (request.method === 'PATCH' && pathname === '/api/projects/project-a/agents/A-1') {
      // Any role can be taken from any agent: the change is saved as it is.
      const body = (await request.json()) as { roles?: object };
      const first = list[0] as { roles: object };
      return Response.json({ agent: { ...first, ...body, roles: body.roles ?? first.roles } });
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
    expect(await sheet.findByText('Builder', { selector: 'strong' })).toBeInTheDocument();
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
        maxSessions: 3,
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

/**
 * The role of each agent beside its tool. No agent is marked as a default and there is no
 * default picker: a role goes to the first agent that has it.
 */
export const Roles: StoryObj<typeof meta> = {
  args: { kind: 'dialog' },
  beforeEach: serveAgents,
  play: async ({ canvasElement }) => {
    const body = within(canvasElement.ownerDocument.body);
    const dialog = within(await body.findByRole('dialog'));
    expect(
      await dialog.findByText(/Claude Code · (Planning and execution|計画と実行)/),
    ).toBeInTheDocument();
    expect(dialog.queryByLabelText(/default|既定/i)).toBeNull();
  },
};

/**
 * The phone sheet: the role picker sits under the tool picker, and taking a role from the first
 * agent is saved without a refusal.
 */
export const RolesOnPhone: StoryObj<typeof meta> = {
  args: { kind: 'sheet' },
  parameters: { viewport: { defaultViewport: 'mobile' } },
  beforeEach: serveAgents,
  play: async ({ canvasElement }) => {
    const body = within(canvasElement.ownerDocument.body);
    const sheet = within(await body.findByRole('dialog'));
    const edits = await sheet.findAllByRole('button', { name: /^(Edit|編集)$/ });
    const edit = edits[0];
    if (!edit) throw new Error('the first agent has no Edit button');
    await userEvent.click(edit);
    const role = sheet.getByLabelText(/^(Role|役割)$/);
    expect(Array.from((role as HTMLSelectElement).options, (o) => o.value)).toEqual([
      'none',
      'planning',
      'execution',
      'both',
    ]);
    await userEvent.selectOptions(role, 'execution');
    await userEvent.click(sheet.getByRole('button', { name: /^(Save|保存)$/ }));
    await waitFor(() => expect(sheet.queryByLabelText(/^(Role|役割)$/)).toBeNull());
    expect(sheet.queryByRole('alert')).toBeNull();
  },
};
