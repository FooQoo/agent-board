import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, within } from 'storybook/test';
import type { RunReason, RunStateInfo } from '../../../shared/api/contracts';
import { StatusLabel } from './StatusLabel';

const reason = (
  state: 'idle' | 'running' | 'paused',
  code: RunReason,
  extra: Partial<RunStateInfo> = {},
): RunStateInfo => ({
  state,
  reason: code,
  since: null,
  retryAt: null,
  startable: false,
  source: 'scheduler',
  ...extra,
});

const meta = {
  title: 'Task/Status/StatusLabel',
  component: StatusLabel,
  args: { kind: 'card', status: 'todo' },
  argTypes: {
    kind: { control: 'radio', options: ['card', 'agent'] },
    monitor: { control: 'boolean' },
  },
} satisfies Meta<typeof StatusLabel>;

export default meta;
type Story = StoryObj<typeof meta>;

export const CardTodo: Story = {
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByText('Todo')).toBeInTheDocument();
  },
};

export const CardDoing: Story = { args: { status: 'doing' } };

export const CardDone: Story = { args: { status: 'done' } };

export const AgentIdle: Story = { args: { kind: 'agent', status: 'idle' } };

export const AgentRunning: Story = { args: { kind: 'agent', status: 'running' } };

export const AgentPaused: Story = { args: { kind: 'agent', status: 'paused' } };

/** A task that waits for an answer shows that over its run state. */
export const AgentAwaitingAnswer: Story = {
  args: { kind: 'agent', status: 'idle', awaitingAnswer: true },
};

/** A run that waits for a free session slot of its agent reads as idle, with the reason. */
export const AgentIdleSlotWait: Story = {
  args: { kind: 'agent', status: 'idle', runState: reason('idle', 'slot_wait') },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByText(/Waiting for a free slot/)).toBeInTheDocument();
  },
};

/** A run held by the provider's usage limit names the time it ends. */
export const AgentPausedLimit: Story = {
  args: {
    kind: 'agent',
    status: 'paused',
    runState: reason('paused', 'rate_limited', { retryAt: '2026-12-01T14:05:00Z' }),
  },
};

/** A run a person stopped says it can resume. */
export const AgentPausedStopped: Story = {
  args: {
    kind: 'agent',
    status: 'paused',
    runState: reason('paused', 'stopped_by_person', { startable: true }),
  },
};

/** A run that stopped after an operation was denied names the operation. */
export const AgentPausedDenied: Story = {
  args: {
    kind: 'agent',
    status: 'paused',
    runState: reason('paused', 'denied', { detail: 'Bash(delete)', startable: true }),
  },
};

/** A running card that recorded nothing for the stall time says so. */
export const AgentRunningStalled: Story = {
  args: { kind: 'agent', status: 'running', runState: reason('running', 'stalled') },
};

/** The monitor shows the agent states with its own words. */
export const MonitorRunning: Story = { args: { kind: 'agent', status: 'running', monitor: true } };

/** The monitor shows an agent that waits for an answer with its own wording and the pause icon. */
export const MonitorAwaitingAnswer: Story = {
  args: { kind: 'agent', status: 'idle', awaitingAnswer: true, monitor: true },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByText('Awaiting answer')).toBeInTheDocument();
  },
};

/** A done card in the monitor reads as a completed lane, with the same check icon as the board. */
export const MonitorDoneLane: Story = {
  args: { kind: 'card', status: 'done', monitor: true },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByText('Done')).toBeInTheDocument();
  },
};
