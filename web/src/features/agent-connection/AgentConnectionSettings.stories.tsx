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

/** Answers the two requests the dialog makes, and puts the real `fetch` back after the Story. */
function serveAgents() {
  const original = globalThis.fetch;
  globalThis.fetch = async (input, init) => {
    const request = new Request(input, init);
    const { pathname } = new URL(request.url);
    if (request.method === 'GET' && pathname === '/api/projects/project-a/agents') {
      return Response.json({ agents });
    }
    const issued = /^\/api\/projects\/project-a\/agents\/([^/]+)\/connect-code$/.exec(pathname);
    if (request.method === 'POST' && issued) {
      const expiresAt = new Date(Date.now() + 10 * 60_000).toISOString();
      return Response.json({ connectCode: { agentId: issued[1], code: 'XB72FQJG', expiresAt } });
    }
    return original(input, init);
  };
  return () => {
    globalThis.fetch = original;
  };
}

/**
 * The phone sheet, opened over the remote entrance: the same "Issue connection code" and switch
 * buttons as the PC dialog, and no note that sends the person to the PC.
 */
export const Phone: StoryObj<typeof meta> = {
  args: { kind: 'sheet' },
  parameters: { viewport: { defaultViewport: 'mobile' } },
  beforeEach: serveAgents,
  play: async ({ canvasElement }) => {
    const body = within(canvasElement.ownerDocument.body);
    const dialog = await body.findByRole('dialog');
    const sheet = within(dialog);
    const connect = await sheet.findByRole('button', { name: /^(Connect|接続)$/ });
    const switchCode = await sheet.findByRole('button', {
      name: /^(Switch connection|接続を切り替え)$/,
    });
    expect(sheet.queryByText(/running the board|動かしている/)).toBeNull();

    await userEvent.click(connect);
    await userEvent.click(
      await sheet.findByRole('button', { name: /Issue connection code|接続コードを発行/ }),
    );
    expect(await sheet.findByText(/XB72FQJG/)).toBeInTheDocument();

    await userEvent.click(switchCode);
    expect(
      await sheet.findByRole('button', { name: /Issue replacement code|切り替えコードを発行/ }),
    ).toBeInTheDocument();
  },
};

/** The same dialog on the PC board. */
export const Desktop: StoryObj<typeof meta> = {
  args: { kind: 'dialog' },
  beforeEach: serveAgents,
};
