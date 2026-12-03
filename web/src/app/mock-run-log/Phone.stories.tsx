import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, waitFor, within } from 'storybook/test';
import { ENDED_LOG, LIVE_LOG } from '../../features/tasks/runlog/runLogSamples';
import { RunLogMock } from './RunLogMock';

const meta = {
  title: 'Mocks/RunLog/Phone',
  component: RunLogMock,
  parameters: { layout: 'fullscreen', storyFrame: 'monitor' },
  globals: { width: 'phone-375' },
  args: {
    plan: 'full',
    kind: 'sheet',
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

/** The sheet reaches the top of the screen on the full plan, and stops short of it today. */
async function expectSheetTop(top: 'screen' | 'below') {
  const sheet = await within(document.body).findByRole('dialog');
  // The surface zooms or slides in; it is measured once it has settled.
  await waitFor(() => {
    const box = sheet.getBoundingClientRect();
    if (top === 'screen') expect(Math.round(box.top)).toBe(0);
    else expect(box.top).toBeGreaterThan(0);
  });
}

/** Today, for comparison: a sheet with a rounded top that leaves the board above it. */
export const Today: Story = {
  args: { plan: 'today' },
  play: () => expectSheetTop('below'),
};

/** The full screen: no rounded top, no pull handle; the close button closes it. */
export const FullScreen: Story = {
  play: () => expectSheetTop('screen'),
};

/** The full screen with an ended run and its Resume button. */
export const FullScreenEnded: Story = {
  args: {
    log: ENDED_LOG,
    status: 'ended',
    run: { state: 'ended', savedSession: true },
    onStart: fn(async () => null),
  },
  play: () => expectSheetTop('screen'),
};
