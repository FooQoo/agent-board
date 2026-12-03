import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor, within } from 'storybook/test';
import { HISTORY_LOG } from '../../features/tasks/runlog/runLogHistory';
import { ENDED_LOG, LIVE_LOG } from '../../features/tasks/runlog/runLogSamples';
import { RunLogMock } from './RunLogMock';

const meta = {
  title: 'Mocks/RunLog/Desktop',
  component: RunLogMock,
  parameters: { layout: 'fullscreen' },
  args: {
    plan: 'full',
    projectId: '0f1e2d3c4b5a69788796a5b4c3d2e1f0',
    taskId: 7,
    title: 'Retire old endpoint',
    log: LIVE_LOG,
    run: { state: 'running', savedSession: false },
    status: 'open',
    onClose: fn(),
    onSendNote: fn(async () => {}),
  },
  beforeEach: () => {
    sessionStorage.clear();
  },
} satisfies Meta<typeof RunLogMock>;
export default meta;
type Story = StoryObj<typeof meta>;

/** The run log fills the dialog edge to edge, so the plans are told apart by its width. */
async function expectWindowWide(width: 'window' | 'dialog') {
  const dialog = await within(document.body).findByRole('dialog');
  // The surface zooms or slides in; it is measured once it has settled.
  await waitFor(() => {
    const box = dialog.getBoundingClientRect();
    if (width === 'window') expect(box.width).toBe(window.innerWidth);
    else expect(box.width).toBeLessThan(window.innerWidth);
  });
}

/** Today, for comparison: the 840px dialog over the board. */
export const Today: Story = {
  args: { plan: 'today' },
  play: () => expectWindowWide('dialog'),
};

/** Plan A: the whole window; the rows and the message field run across the full width. */
export const PlanAFullWidth: Story = {
  args: { plan: 'full' },
  play: () => expectWindowWide('window'),
};

/** Plan B: the whole window; the rows and the message field keep today's line length in the middle. */
export const PlanBReadableWidth: Story = {
  args: { plan: 'measure' },
  play: () => expectWindowWide('window'),
};

/** Plan A with the whole history of a card that ran several times. */
export const PlanAWholeHistory: Story = {
  args: {
    plan: 'full',
    log: HISTORY_LOG,
    status: 'ended',
    run: { state: 'ended', savedSession: true },
  },
  play: () => expectWindowWide('window'),
};

/** Plan B with an ended run and its Resume button. */
export const PlanBEnded: Story = {
  args: {
    plan: 'measure',
    log: ENDED_LOG,
    status: 'ended',
    run: { state: 'ended', savedSession: true },
    onStart: fn(async () => null),
  },
  play: () => expectWindowWide('window'),
};
