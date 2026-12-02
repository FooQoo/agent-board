import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import '@/shared/i18n';
import type { Agent } from '../../../shared/api/agents';
import { AskAiDialog } from './AskAiDialog';
import type { PickerTask } from './pickerTasks';

function agent(id: string, name: string, over: Partial<Agent> = {}): Agent {
  return {
    id,
    name,
    roles: { planning: true, execution: true },
    maxSessions: 1,
    tool: 'claude-code',
    archivedAt: null,
    connection: null,
    ...over,
  };
}

const AGENTS = [
  agent('A-1', 'Aoi'),
  agent('A-2', 'Ren', { roles: { planning: false, execution: true }, tool: 'codex' }),
  agent('A-3', 'Mio', { tool: null }),
];
const TASKS: PickerTask[] = [{ id: 648, title: 'Keep the phone draft', taskStatus: 'todo' }];

const chip = () => screen.findByRole('button', { name: /^Agent: / });
const choose = async (user: ReturnType<typeof userEvent.setup>, name: RegExp) => {
  await user.click(await chip());
  await user.click(await screen.findByRole('radio', { name }));
};
const send = () => screen.getByRole('button', { name: 'Send request' }) as HTMLButtonElement;

describe('the agent of a request with no card', () => {
  it('lists the agents with a tool, starts on the default, and sends no agent for it', async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn(async () => {});
    render(<AskAiDialog onClose={vi.fn()} onSubmit={onSubmit} loadAgents={async () => AGENTS} />);
    expect((await chip()).textContent).toContain('Aoi');
    await user.click(await chip());
    const options = screen.getAllByRole('radio').map((option) => option.textContent);
    expect(options).toEqual([
      expect.stringContaining('Aoi (default)'),
      expect.stringContaining('Ren'),
    ]);
    expect(screen.getByRole('radio', { name: /Aoi/ }).getAttribute('aria-checked')).toBe('true');
    await user.keyboard('{Escape}');
    await user.type(screen.getByRole('textbox', { name: 'What would you like done?' }), 'Plan it');
    await user.click(send());
    expect(onSubmit).toHaveBeenCalledWith(expect.not.objectContaining({ agentId: 'A-1' }));
  });

  it('sends the agent the person chose', async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn(async () => {});
    render(<AskAiDialog onClose={vi.fn()} onSubmit={onSubmit} loadAgents={async () => AGENTS} />);
    await choose(user, /Ren/);
    expect((await chip()).textContent).toContain('Ren');
    await user.type(screen.getByRole('textbox', { name: 'What would you like done?' }), 'Plan it');
    await user.click(send());
    expect(onSubmit).toHaveBeenCalledWith(expect.objectContaining({ agentId: 'A-2' }));
  });

  it('holds the send and points to the settings when no agent can plan by default', async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn(async () => {});
    const none = [agent('A-2', 'Ren', { roles: { planning: false, execution: true } })];
    render(<AskAiDialog onClose={vi.fn()} onSubmit={onSubmit} loadAgents={async () => none} />);
    await user.type(screen.getByRole('textbox', { name: 'What would you like done?' }), 'Plan it');
    expect(await screen.findByText(/No agent has the planning role/)).toBeTruthy();
    expect(send().disabled).toBe(true);
    // Choosing an agent explicitly lets it plan.
    await choose(user, /Ren/);
    expect(send().disabled).toBe(false);
  });

  it('says so when no agent has a tool, and leaves the refusal to the server', async () => {
    const user = userEvent.setup();
    render(
      <AskAiDialog
        onClose={vi.fn()}
        onSubmit={vi.fn()}
        loadAgents={async () => [agent('A-1', 'Aoi', { tool: null })]}
      />,
    );
    expect(await screen.findByText(/No agent can plan yet/)).toBeTruthy();
    expect(screen.queryByRole('button', { name: /^Agent: / })).toBeNull();
    await user.type(screen.getByRole('textbox', { name: 'What would you like done?' }), 'Plan it');
    expect(send().disabled).toBe(false);
  });

  it('has no menu for a request to a card, which goes to the card’s agent', async () => {
    const user = userEvent.setup();
    render(
      <AskAiDialog
        tasks={TASKS}
        onClose={vi.fn()}
        onSubmit={vi.fn()}
        loadAgents={async () => AGENTS}
      />,
    );
    await chip();
    await user.click(screen.getByRole('button', { name: 'Card' }));
    await user.click(await screen.findByRole('button', { name: /#648/ }));
    await waitFor(() => expect(screen.queryByRole('button', { name: /^Agent: / })).toBeNull());
  });
});
