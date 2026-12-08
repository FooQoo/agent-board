import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import '@/shared/i18n';
import { AskAiDialog } from './AskAiDialog';
import type { PickerTask } from './pickerTasks';

const AOI = { id: 'A-1', name: 'Aoi' };

const TASKS: PickerTask[] = [
  { id: 552, title: 'Jump from a result', taskStatus: 'doing', agentStatus: 'running' },
  { id: 651, title: 'Hide the project name', taskStatus: 'doing', agentStatus: 'paused' },
  {
    id: 640,
    title: 'Shorten the wording',
    taskStatus: 'doing',
    agentStatus: 'paused',
    awaitingAnswer: true,
    openQuestionIds: ['Q-12', 'Q-9'],
    assignedAgent: AOI,
  },
  { id: 633, title: 'Fix the order', taskStatus: 'doing', agentStatus: 'idle' },
  { id: 648, title: 'Keep the phone draft', taskStatus: 'todo' },
  { id: 660, title: 'More export formats', taskStatus: 'backlog' },
  { id: 559, title: 'Align the spacing', taskStatus: 'done' },
];

const field = () => screen.getByRole('textbox', { name: 'What would you like done?' });
const row = (id: number) => screen.findByRole('button', { name: new RegExp(`#${id}(?!\\d)`) });
const pickCard = async (user: ReturnType<typeof userEvent.setup>, id: number) => {
  await user.click(screen.getByRole('button', { name: /^(Card|#\d+)$/ }));
  await user.click(await row(id));
  await waitFor(() => expect(screen.queryByRole('searchbox')).toBeNull());
};

describe('the card target of the Ask AI composer', () => {
  it('has no card button without tasks', () => {
    render(<AskAiDialog onClose={vi.fn()} onSubmit={vi.fn()} />);
    expect(screen.queryByRole('button', { name: 'Card' })).toBeNull();
  });

  it('says a planning session starts when no card is picked', () => {
    render(<AskAiDialog tasks={TASKS} onClose={vi.fn()} onSubmit={vi.fn()} />);
    expect(screen.getByText('Starts a planning session')).toBeTruthy();
  });

  it('shows the status of a card, not its lane, for a Doing card, and disables a Done card', async () => {
    const user = userEvent.setup();
    render(<AskAiDialog tasks={TASKS} onClose={vi.fn()} onSubmit={vi.fn()} />);
    await user.click(screen.getByRole('button', { name: 'Card' }));
    const text = (id: number) => row(id).then((button) => button.textContent ?? '');
    expect(await text(552)).toContain('Running');
    expect(await text(552)).not.toContain('Doing');
    expect(await text(651)).toContain('Paused');
    expect(await text(640)).toContain('Awaiting answer');
    expect(await text(633)).toContain('Idle');
    expect(await text(648)).toContain('Todo');
    expect(await text(660)).toContain('Backlog');
    const done = await row(559);
    expect(done.textContent).toContain('Done');
    expect((done as HTMLButtonElement).disabled).toBe(true);
    // Search by number and by title.
    const search = screen.getByRole('searchbox');
    await user.type(search, '55');
    expect(screen.getAllByRole('listitem')).toHaveLength(2);
    await user.clear(search);
    await user.type(search, 'phone');
    expect(screen.getAllByRole('listitem')).toHaveLength(1);
    await user.type(search, 'zzz');
    expect(screen.getByText('No matching cards.')).toBeTruthy();
  });

  it('shows one preview line per state and removes the card with the cross', async () => {
    const user = userEvent.setup();
    render(<AskAiDialog tasks={TASKS} onClose={vi.fn()} onSubmit={vi.fn()} />);
    const lines: [number, string][] = [
      [660, 'Saved on the card; the planning agent revises the card to follow it'],
      [648, 'Saved on the card; the planning agent revises the card to follow it'],
      [552, 'Delivered to the running session after its next tool call'],
      [651, 'Resumes the saved session with this note'],
      [633, 'Resumes the saved session with this note'],
      [640, 'Recorded as the answer to the open question'],
    ];
    for (const [id, line] of lines) {
      await pickCard(user, id);
      expect(screen.getByText(line)).toBeTruthy();
      // The "Card" button keeps its label; the chosen card shows above the toolbar.
      expect(screen.getByRole('button', { name: 'Card' })).toBeTruthy();
      expect(screen.queryByRole('button', { name: `#${id}` })).toBeNull();
    }
    await user.click(screen.getByRole('button', { name: 'Remove the target' }));
    expect(screen.getByText('Starts a planning session')).toBeTruthy();
    expect(screen.getByRole('button', { name: 'Card' })).toBeTruthy();
  });

  it('sends the card number with the text', async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn(async () => {});
    render(<AskAiDialog tasks={TASKS} onClose={vi.fn()} onSubmit={onSubmit} />);
    await pickCard(user, 552);
    await user.type(field(), 'Use the short wording');
    await user.click(screen.getByRole('button', { name: 'Send request' }));
    await waitFor(() => expect(onSubmit).toHaveBeenCalledTimes(1));
    expect(onSubmit).toHaveBeenCalledWith({
      text: 'Use the short wording',
      attachments: [],
      targetTaskId: 552,
    });
  });

  it('sends no card number without a card', async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn(async () => {});
    render(<AskAiDialog tasks={TASKS} onClose={vi.fn()} onSubmit={onSubmit} />);
    await user.type(field(), 'Plan the export');
    await user.click(screen.getByRole('button', { name: 'Send request' }));
    await waitFor(() => expect(onSubmit).toHaveBeenCalledTimes(1));
    expect(onSubmit).toHaveBeenCalledWith({ text: 'Plan the export', attachments: [] });
  });

  it('shows the lowest open question of an Awaiting-answer card and offers "Send answer"', async () => {
    const user = userEvent.setup();
    const loadQuestion = vi.fn(async () => 'Updated or New?');
    render(
      <AskAiDialog
        tasks={TASKS}
        loadQuestion={loadQuestion}
        onClose={vi.fn()}
        onSubmit={vi.fn()}
      />,
    );
    await pickCard(user, 640);
    expect(await screen.findByText('Updated or New?')).toBeTruthy();
    expect(loadQuestion).toHaveBeenCalledWith('Q-9');
    await user.type(field(), 'New');
    expect(screen.getByRole('button', { name: 'Send answer' })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'Send request' })).toBeNull();
  });

  it('keeps the answer sendable when the question cannot be read', async () => {
    const user = userEvent.setup();
    render(
      <AskAiDialog
        tasks={TASKS}
        loadQuestion={async () => {
          throw new Error('offline');
        }}
        onClose={vi.fn()}
        onSubmit={vi.fn()}
      />,
    );
    await pickCard(user, 640);
    await user.type(field(), 'New');
    expect(screen.getByRole('button', { name: 'Send answer' })).toHaveProperty('disabled', false);
  });

  it('offers a note or a stop for a Running card, and sends the stop', async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn(async () => {});
    render(<AskAiDialog tasks={TASKS} onClose={vi.fn()} onSubmit={onSubmit} />);
    await pickCard(user, 651);
    expect(screen.queryByRole('radio', { name: 'Stop the run' })).toBeNull();
    await pickCard(user, 552);
    expect(screen.getByRole('radio', { name: 'Send note' }).getAttribute('aria-checked')).toBe(
      'true',
    );
    await user.click(screen.getByRole('radio', { name: 'Stop the run' }));
    expect(
      screen.getByText('Stops the run; the session is kept so you can resume it'),
    ).toBeTruthy();
    await user.type(field(), 'Stop, then use the short wording');
    await user.click(screen.getByRole('button', { name: 'Stop and send' }));
    await waitFor(() => expect(onSubmit).toHaveBeenCalledTimes(1));
    expect(onSubmit).toHaveBeenCalledWith({
      text: 'Stop, then use the short wording',
      attachments: [],
      targetTaskId: 552,
      stop: true,
    });
  });

  it('offers going on to implementation only without a card, off by default', async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn(async () => {});
    render(<AskAiDialog tasks={TASKS} onClose={vi.fn()} onSubmit={onSubmit} />);
    expect(screen.getByRole('radio', { name: 'Plan only' }).getAttribute('aria-checked')).toBe(
      'true',
    );
    await user.type(field(), 'Add hello.txt');
    await user.click(screen.getByRole('button', { name: 'Send request' }));
    await waitFor(() => expect(onSubmit).toHaveBeenCalledTimes(1));
    expect(onSubmit).toHaveBeenLastCalledWith({ text: 'Add hello.txt', attachments: [] });
  });

  it('sends implement when the choice is picked, and drops the choice for a card', async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn(async () => {});
    render(<AskAiDialog tasks={TASKS} onClose={vi.fn()} onSubmit={onSubmit} />);
    await user.click(screen.getByRole('radio', { name: 'Go on to implementation' }));
    expect(
      screen.getByText(
        'Plans it; a small request goes on to implementation, a larger one stops in the Backlog',
      ),
    ).toBeTruthy();
    await pickCard(user, 648);
    expect(screen.queryByRole('radio', { name: 'Go on to implementation' })).toBeNull();
    await user.click(screen.getByRole('button', { name: 'Remove the target' }));
    await user.type(field(), 'Add hello.txt');
    await user.click(screen.getByRole('button', { name: 'Send request' }));
    await waitFor(() => expect(onSubmit).toHaveBeenCalledTimes(1));
    expect(onSubmit).toHaveBeenLastCalledWith({
      text: 'Add hello.txt',
      attachments: [],
      implement: true,
    });
  });

  it('starts from the first choice again for the next card', async () => {
    const user = userEvent.setup();
    render(<AskAiDialog tasks={TASKS} onClose={vi.fn()} onSubmit={vi.fn()} />);
    await pickCard(user, 552);
    await user.click(screen.getByRole('radio', { name: 'Stop the run' }));
    await pickCard(user, 648);
    await pickCard(user, 552);
    expect(screen.getByRole('radio', { name: 'Send note' }).getAttribute('aria-checked')).toBe(
      'true',
    );
  });

  it('offers to withdraw the question of an Awaiting-answer card and sends that', async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn(async () => {});
    render(
      <AskAiDialog
        tasks={TASKS}
        loadQuestion={async () => 'Updated or New?'}
        onClose={vi.fn()}
        onSubmit={onSubmit}
      />,
    );
    await pickCard(user, 640);
    expect(await screen.findByText('Updated or New?')).toBeTruthy();
    await user.type(field(), 'Something else first');
    await user.click(screen.getByRole('radio', { name: 'Send a different request' }));
    expect(
      screen.getByText('Withdraws the open question and keeps this as a note on the card'),
    ).toBeTruthy();
    // The question stays in view, and the button no longer says "answer".
    expect(screen.getByText('Updated or New?')).toBeTruthy();
    await user.click(screen.getByRole('button', { name: 'Send request' }));
    await waitFor(() => expect(onSubmit).toHaveBeenCalledTimes(1));
    expect(onSubmit).toHaveBeenCalledWith({
      text: 'Something else first',
      attachments: [],
      targetTaskId: 640,
      ifAwaiting: 'withdraw',
    });
  });

  it('keeps the text and the card and shows the reason when the send is refused', async () => {
    const user = userEvent.setup();
    const onSubmit = vi.fn(async () => {
      throw new Error('The agent that plans the request has no tool set.');
    });
    render(<AskAiDialog tasks={TASKS} onClose={vi.fn()} onSubmit={onSubmit} />);
    await user.type(field(), 'Plan the export');
    await user.click(screen.getByRole('button', { name: 'Send request' }));
    expect(await screen.findByRole('alert')).toHaveProperty(
      'textContent',
      'The agent that plans the request has no tool set.',
    );
    expect(field()).toHaveProperty('value', 'Plan the export');
  });
});
