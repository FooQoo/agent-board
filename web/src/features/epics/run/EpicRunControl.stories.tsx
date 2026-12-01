import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, userEvent, within } from 'storybook/test';
import type { Agent } from '../../../shared/api/agents';
import { EpicRunControl } from './EpicRunControl';
import { NO_RUN } from '../../../shared/api/epicRun';

const agent = (id: string, name: string): Agent => ({
  id,
  name,
  roles: { planning: false, execution: true },
  tool: 'claude-code',
  maxSessions: 3,
  isPlanningDefault: false,
  isExecutionDefault: false,
  archivedAt: null,
  connection: null,
});

const meta = {
  title: 'Epic/Run/EpicRunControl',
  component: EpicRunControl,
  args: {
    run: { ...NO_RUN, agentId: 'A-2' },
    agents: [agent('A-1', 'Planner'), agent('A-2', 'Coder')],
    busy: false,
    error: null,
    onStart: fn(),
    onStop: fn(),
    onAgent: fn(),
  },
} satisfies Meta<typeof EpicRunControl>;

export default meta;
type Story = StoryObj<typeof meta>;

const stopped = (kind: string, taskId: number | null) => ({
  ...NO_RUN,
  agentId: 'A-2',
  state: 'stopped' as const,
  stop: { kind, taskId, message: kind },
});

/** An epic with an agent that has not run: "Run now", pressed once, with no confirmation. */
export const Idle: Story = {
  play: async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    await userEvent.click(canvas.getByRole('button', { name: 'Run now' }));
    await expect(args.onStart).toHaveBeenCalledTimes(1);
    await expect(canvas.queryByRole('status')).not.toBeInTheDocument();
  },
};

/** The epic's one agent is chosen beside the button; the cards of the epic take it over. */
export const ChooseAgent: Story = {
  play: async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    await userEvent.selectOptions(canvas.getByRole('combobox', { name: 'Agent' }), 'A-1');
    await expect(args.onAgent).toHaveBeenCalledWith('A-1');
  },
};

/** An epic with no agent cannot run: the button is disabled and the line says why. */
export const NoAgent: Story = {
  args: {
    run: { ...NO_RUN, stop: { kind: 'no_agent', taskId: null, message: 'no agent' } },
  },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(canvas.getByRole('button', { name: 'Run now' })).toBeDisabled();
    await expect(canvas.getByRole('status')).toHaveTextContent('Choose an agent for this epic');
  },
};

/** While it goes, the same button stops the run and the line names the card being done. */
export const Running: Story = {
  args: { run: { ...NO_RUN, agentId: 'A-2', state: 'running', currentTaskId: 12 } },
  play: async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    await expect(canvas.getByRole('status')).toHaveTextContent('Working on card #12');
    await expect(canvas.getByRole('combobox', { name: 'Agent' })).toBeDisabled();
    await userEvent.click(canvas.getByRole('button', { name: 'Stop the run' }));
    await expect(args.onStop).toHaveBeenCalledTimes(1);
  },
};

/** Once the epic has run, its one log opens from the control; each card is a section of it. */
export const WithLog: Story = {
  args: { run: { ...NO_RUN, agentId: 'A-2', anchorTaskId: 14 }, onOpenLog: fn() },
  play: async ({ canvasElement, args }) => {
    await userEvent.click(within(canvasElement).getByRole('button', { name: 'Run log' }));
    await expect(args.onOpenLog).toHaveBeenCalledTimes(1);
  },
};

/** A card waits for an answer: the run stopped, and the button continues the same session. */
export const StoppedForQuestion: Story = {
  args: { run: stopped('question', 12) },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(canvas.getByRole('status')).toHaveTextContent('card #12 waits for an answer');
    await expect(canvas.getByRole('button', { name: 'Continue the run' })).toBeEnabled();
  },
};

/** A failed run stops at the card it was on. */
export const StoppedForFailure: Story = {
  args: { run: stopped('failed', 13) },
  play: async ({ canvasElement }) => {
    const note = within(canvasElement).getByRole('status');
    await expect(note).toHaveTextContent('the run failed at card #13');
    await expect(note).toHaveAttribute('data-stop-kind', 'failed');
  },
};

/** The session ended before every card was done. */
export const StoppedEarly: Story = {
  args: { run: stopped('ended', 14) },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByRole('status')).toHaveTextContent(
      'the session ended before card #14 was done',
    );
  },
};

/** A tool that cannot start subagents does the cards one after another in one session, and says why. */
export const Sequential: Story = {
  args: {
    run: {
      ...NO_RUN,
      agentId: 'A-2',
      mode: 'sequential',
      modeReason: 'the agent’s tool cannot start subagents.',
    },
  },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByRole('status')).toHaveTextContent(
      'one after another in one session',
    );
  },
};

/** After the last card there is nothing to run. */
export const NothingLeft: Story = {
  args: { run: { ...NO_RUN, stop: { kind: 'nothing_left', taskId: null, message: 'none' } } },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(canvas.getByRole('status')).toHaveTextContent('no card is left to run');
    await expect(canvas.getByRole('button', { name: 'Run now' })).toBeDisabled();
  },
};

/** A person's stop of the run. */
export const StoppedByPerson: Story = {
  args: { run: stopped('person', null) },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByRole('status')).toHaveTextContent('Stopped by you');
  },
};

/** A start the server refused shows its reason and leaves the button usable. */
export const StartFailed: Story = {
  args: { error: 'The epic was not found.' },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByRole('status')).toHaveTextContent(
      'The epic was not found.',
    );
  },
};

/** The button is disabled while a press is being sent. */
export const Busy: Story = {
  args: { busy: true },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByRole('button', { name: 'Run now' })).toBeDisabled();
  },
};

/** The Japanese labels and reasons. */
export const Japanese: Story = {
  globals: { locale: 'ja' },
  args: { run: stopped('question', 12) },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(canvas.getByRole('button', { name: '実行を続ける' })).toBeVisible();
    await expect(canvas.getByRole('status')).toHaveTextContent('カード #12 が回答を待っています');
    await expect(canvas.getByRole('combobox', { name: '担当エージェント' })).toBeVisible();
  },
};

/** A narrow column wraps the agent, the button, and the line. */
export const Narrow: Story = {
  args: { run: stopped('failed', 13) },
  decorators: [
    (Story) => (
      <div style={{ width: 240 }}>
        <Story />
      </div>
    ),
  ],
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByRole('status')).toBeVisible();
  },
};
