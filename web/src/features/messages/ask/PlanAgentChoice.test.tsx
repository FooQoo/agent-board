import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import '@/shared/i18n';
import type { Agent } from '../../../shared/model/agents';
import { AskAiDialog, type AskAiInput } from './AskAiDialog';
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
const TASKS: PickerTask[] = [
  { id: 648, title: 'Keep the phone draft', taskStatus: 'todo', assignedAgent: AGENTS[1] },
];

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

  it('shows the card’s own agent for a request to a card, and says why it cannot change', async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn(async (_input: AskAiInput) => {});
    render(
      <AskAiDialog
        tasks={[
          ...TASKS,
          { id: 650, title: 'Fold the footer', taskStatus: 'todo', assignedAgent: AGENTS[0] },
        ]}
        onClose={vi.fn()}
        onSubmit={onSubmit}
        loadAgents={async () => AGENTS}
      />,
    );
    await chip();
    await user.click(screen.getByRole('button', { name: 'Card' }));
    await user.click(await screen.findByRole('button', { name: /#648/ }));
    const cardAgent = await screen.findByRole('button', { name: 'Agent: Ren' });
    expect(cardAgent.textContent).toContain('Codex');
    // The "Card" button keeps its label: the chosen card shows above the toolbar.
    expect(screen.getByRole('button', { name: 'Card' })).toBeTruthy();
    await user.click(cardAgent);
    expect(screen.queryByRole('dialog', { name: 'Agent' })).toBeNull();
    expect((await screen.findByRole('status')).textContent ?? '').toContain(
      "The card already has an agent, so it can't be changed here.",
    );
    // Another card shows its agent instead.
    await user.click(screen.getByRole('button', { name: 'Card' }));
    await user.click(await screen.findByRole('button', { name: /#650/ }));
    expect(await screen.findByRole('button', { name: 'Agent: Aoi' })).toBeTruthy();
    await user.type(screen.getByRole('textbox', { name: 'What would you like done?' }), 'Note');
    await user.click(send());
    await waitFor(() => expect(onSubmit).toHaveBeenCalledTimes(1));
    expect(onSubmit.mock.calls[0]?.[0]).toMatchObject({ targetTaskId: 650 });
    expect(onSubmit.mock.calls[0]?.[0]).not.toHaveProperty('agentId');
  });

  it('names a card with no agent by its assignee, and goes back to the menu without a card', async () => {
    const user = userEvent.setup();
    render(
      <AskAiDialog
        tasks={[{ id: 651, title: 'No agent yet', taskStatus: 'backlog', assignee: 'ai' }]}
        onClose={vi.fn()}
        onSubmit={vi.fn()}
        loadAgents={async () => AGENTS}
      />,
    );
    await chip();
    await user.click(screen.getByRole('button', { name: 'Card' }));
    await user.click(await screen.findByRole('button', { name: /#651/ }));
    expect(await screen.findByRole('button', { name: 'Agent: AI' })).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Remove the target' }));
    expect(await screen.findByRole('button', { name: /^Agent: Aoi/ })).toBeTruthy();
  });
});
