import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, within } from 'storybook/test';
import { laneStatus, runStatus } from '../../../shared/api/cardStatus';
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
  args: { status: laneStatus('todo') },
} satisfies Meta<typeof StatusLabel>;

export default meta;
type Story = StoryObj<typeof meta>;

export const CardTodo: Story = {
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByText('Todo')).toBeInTheDocument();
  },
};

export const CardDoing: Story = { args: { status: laneStatus('doing') } };

/** A done card reads as the completed lane, with the check icon, on the PC and on the phone. */
export const CardDone: Story = {
  args: { status: laneStatus('done') },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByText('Done')).toBeInTheDocument();
  },
};

export const AgentIdle: Story = { args: { status: runStatus('idle') } };

export const AgentRunning: Story = { args: { status: runStatus('running') } };

export const AgentPaused: Story = { args: { status: runStatus('paused') } };

/** A task that waits for an answer shows that over its run state, with the pause icon. */
export const AgentAwaitingAnswer: Story = {
  args: { status: runStatus('idle', true) },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByText('Awaiting answer')).toBeInTheDocument();
  },
};

/** A run that waits for a free session slot of its agent reads as idle, with the reason. */
export const AgentIdleSlotWait: Story = {
  args: { status: runStatus('idle', false, reason('idle', 'slot_wait')) },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByText(/Waiting for a free slot/)).toBeInTheDocument();
  },
};

/** A run held by the provider's usage limit names the time it ends. */
export const AgentPausedLimit: Story = {
  args: {
    status: runStatus(
      'paused',
      false,
      reason('paused', 'rate_limited', { retryAt: '2026-12-01T14:05:00Z' }),
    ),
  },
};

/** A run a person stopped says it can resume. */
export const AgentPausedStopped: Story = {
  args: {
    status: runStatus('paused', false, reason('paused', 'stopped_by_person', { startable: true })),
  },
};

/** A run that stopped after an operation was denied names the operation. */
export const AgentPausedDenied: Story = {
  args: {
    status: runStatus(
      'paused',
      false,
      reason('paused', 'denied', { detail: 'Bash(delete)', startable: true }),
    ),
  },
};

/** A running card that recorded nothing for the stall time says so. */
export const AgentRunningStalled: Story = {
  args: { status: runStatus('running', false, reason('running', 'stalled')) },
};
