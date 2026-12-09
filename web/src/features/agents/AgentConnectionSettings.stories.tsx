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

/** A provider the user registered in the provider registry; the board names none itself. */
const providers = [
  {
    id: 'example-agent',
    label: 'Example Agent',
    tool: 'external:example-agent',
    autoApproveArgs: [],
  },
];

/** Answers the request the dialog makes, and puts the real `fetch` back after the Story. */
function serveList(initial: readonly object[]) {
  const list = [...initial];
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
    if (request.method === 'POST' && pathname === '/api/projects/project-a/agents') {
      const body = (await request.json()) as object;
      const agent = {
        id: `A-${list.length + 1}`,
        tool: null,
        maxSessions: 3,
        archivedAt: null,
        connection: null,
        ...body,
      };
      list.push(agent);
      return Response.json({ agent }, { status: 201 });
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
    // No line about the terms of a provider is shown.
    expect(dialog.queryByText(/between you and that provider/)).toBeNull();
    const edits = await dialog.findAllByRole('button', { name: /^(Edit|編集)$/ });
    const edit = edits[2];
    if (!edit) throw new Error('the third agent has no Edit button');
    await userEvent.click(edit);
    const tools = await dialog.findAllByRole('radio');
    expect(tools.map((radio) => radio.closest('label')?.textContent)).toContain('Example Agent');
  },
};

/**
 * One row for each agent: the tool, the role, the limit of sessions and the connection as chips.
 * Contact details and the terms of a provider are not on the screen.
 */
export const Roles: StoryObj<typeof meta> = {
  args: { kind: 'dialog' },
  beforeEach: serveAgents,
  play: async ({ canvasElement }) => {
    const body = within(canvasElement.ownerDocument.body);
    const dialog = within(await body.findByRole('dialog'));
    await dialog.findByText('Builder', { selector: 'strong' });
    const rows = Array.from(
      body.getByRole('dialog').querySelectorAll<HTMLElement>('.agent-settings__list > li'),
    );
    expect(rows).toHaveLength(2);
    const first = within(rows[0] as HTMLElement);
    expect(first.getByText('Claude Code')).toBeInTheDocument();
    expect(first.getByText(/^(Planning and execution|計画と実行)$/)).toBeInTheDocument();
    expect(
      first.getByText(/^(Up to 3 plans and 3 runs at once|計画・実行 各3件まで)$/),
    ).toBeInTheDocument();
    expect(first.getByText(/^(Waiting|待機中)$/)).toBeInTheDocument();
    expect(within(rows[1] as HTMLElement).getByText(/^(In use|使用中)$/)).toBeInTheDocument();
    expect(dialog.queryByText(/@|terms|規約|連絡先/i)).toBeNull();
  },
};

/**
 * The phone sheet: the role choice sits under the tool choice, and taking a role from the first
 * agent is saved without a refusal. The rows keep their chips on a narrow screen.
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
    const role = sheet.getByRole('radiogroup', { name: /^(Role|役割)$/ });
    expect(
      within(role)
        .getAllByRole('radio')
        .map((radio) => radio.closest('label')?.textContent),
    ).toEqual([
      expect.stringMatching(/^(None|なし)$/),
      expect.stringMatching(/^(Planning|計画)$/),
      expect.stringMatching(/^(Execution|実行)$/),
      expect.stringMatching(/^(Planning and execution|計画と実行)$/),
    ]);
    await userEvent.click(within(role).getAllByRole('radio')[2] as HTMLElement);
    await userEvent.click(sheet.getByRole('button', { name: /^(Save|保存)$/ }));
    // The form closes only when the save succeeds.
    await waitFor(() =>
      expect(sheet.queryByRole('radiogroup', { name: /^(Role|役割)$/ })).toBeNull(),
    );
  },
};

/**
 * A project without an agent on the PC: one line of help, in the settings text style, points at
 * Add agent in the footer, the one way to register the first agent.
 */
export const NoAgent: StoryObj<typeof meta> = {
  args: { kind: 'dialog' },
  beforeEach: () => serveList([]),
  play: async ({ canvasElement }) => {
    const body = within(canvasElement.ownerDocument.body);
    const dialog = within(await body.findByRole('dialog'));
    const help = await dialog.findByText(/^(No agent yet\.|まだエージェントがいません。)/);
    expect(getComputedStyle(help).fontSize).toBe('13px');
    await userEvent.click(dialog.getByRole('button', { name: /^(Add agent|エージェントを追加)$/ }));
    await userEvent.type(await dialog.findByLabelText(/^(Name|名前)$/), 'Builder');
    const tool = dialog.getByRole('radiogroup', { name: /^(Tool|ツール)$/ });
    await userEvent.click(within(tool).getByRole('radio', { name: 'Codex' }));
    const role = dialog.getByRole('radiogroup', { name: /^(Role|役割)$/ });
    await userEvent.click(
      within(role).getByRole('radio', { name: /^(Planning and execution|計画と実行)$/ }),
    );
    await userEvent.click(dialog.getByRole('button', { name: /^(Save|保存)$/ }));
    // The first agent is in the list, and the help for a project without an agent is gone.
    expect(await dialog.findByText('Builder', { selector: 'strong' })).toBeInTheDocument();
    expect(dialog.getByText(/^(Planning and execution|計画と実行)$/)).toBeInTheDocument();
    expect(dialog.queryByText(/^(No agent yet\.|まだエージェントがいません。)/)).toBeNull();
  },
};

/** The same project on a phone, in Japanese and dark. */
export const NoAgentPhoneJapaneseDark: StoryObj<typeof meta> = {
  args: { kind: 'sheet' },
  globals: { width: 'phone-375', locale: 'ja', mode: 'dark' },
  beforeEach: () => serveList([]),
};

/** The sheet on a phone in Japanese and dark; Add agent sits in the footer. */
export const PhoneJapaneseDark: StoryObj<typeof meta> = {
  args: { kind: 'sheet' },
  globals: { width: 'phone-375', locale: 'ja', mode: 'dark' },
  beforeEach: serveAgents,
};

/** The dialog on the PC in dark, with Add agent in the footer. */
export const DesktopDark: StoryObj<typeof meta> = {
  args: { kind: 'dialog' },
  globals: { mode: 'dark' },
  beforeEach: serveAgents,
  play: async ({ canvasElement }) => {
    const body = within(canvasElement.ownerDocument.body);
    const add = await body.findByRole('button', { name: /^(Add agent|エージェントを追加)/ });
    // The dialog fades in.
    await waitFor(() => expect(add).toBeVisible());
  },
};
