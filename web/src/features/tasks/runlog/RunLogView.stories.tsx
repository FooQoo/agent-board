import type { Meta, StoryObj } from '@storybook/react-vite';
import { useEffect, useState } from 'react';
import { expect, userEvent, waitFor, within } from 'storybook/test';
import { RunLogView } from './RunLogView';
import { realisticEvents } from './runLogFixtures';
import { SAMPLE_EVENTS, manyEvents } from './runLogSamples';

const meta = {
  title: 'Task/RunLog/RunLogView',
  component: RunLogView,
  parameters: { layout: 'padded' },
  args: { events: SAMPLE_EVENTS, status: 'open', loaded: true },
  decorators: [
    (Story) => (
      <div style={{ display: 'flex', flexDirection: 'column', height: 420, maxWidth: 640 }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof RunLogView>;
export default meta;
type Story = StoryObj<typeof meta>;

export const Conversation: Story = {};

export const ToolOutputExpanded: Story = {
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    const output = view.getAllByRole('group', { name: 'Output' })[0] as HTMLElement;
    await expect(output.textContent?.split('\n')).toHaveLength(6);
    await userEvent.click(view.getByRole('button', { name: /Show all/ }));
    await expect(output.textContent?.split('\n')).toHaveLength(24);
    await userEvent.click(view.getByRole('button', { name: 'Show less' }));
    await expect(output.textContent?.split('\n')).toHaveLength(6);
  },
};

export const Connecting: Story = { args: { events: [], loaded: false, status: 'connecting' } };

export const WaitingForOutput: Story = { args: { events: [], status: 'open' } };

export const Unavailable: Story = {
  args: { events: [], loaded: false, status: 'error', error: 'This card has no run.' },
};

export const EarlierEventsLeftOut: Story = { args: { omittedBefore: 1500 } };

export const Reconnecting: Story = { args: { status: 'reconnecting' } };

function Growing() {
  const [count, setCount] = useState(30);
  return (
    <>
      <button type="button" onClick={() => setCount((n) => n + 3)}>
        Add three events
      </button>
      <RunLogView events={manyEvents(count)} status="open" loaded />
    </>
  );
}

/** At the bottom the view follows; once scrolled up it stays and offers a button to the news. */
export const NewEventsButton: Story = {
  render: () => <Growing />,
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    const log = view.getByRole('log');
    await waitFor(() => expect(log.scrollHeight).toBeGreaterThan(log.clientHeight));
    await waitFor(() =>
      expect(log.scrollHeight - log.scrollTop - log.clientHeight).toBeLessThanOrEqual(24),
    );
    log.scrollTop = 0;
    log.dispatchEvent(new Event('scroll'));
    await userEvent.click(view.getByRole('button', { name: 'Add three events' }));
    const jump = await view.findByRole('button', { name: '3 new events' });
    await userEvent.click(jump);
    await waitFor(() => expect(view.queryByRole('button', { name: /new events/ })).toBeNull());
    await expect(log.scrollHeight - log.scrollTop - log.clientHeight).toBeLessThanOrEqual(24);
  },
};

const LONG_RUN = realisticEvents(360);
const WORST_CASE = realisticEvents(2000);

/** A long run: about 360 events, over half of them tool calls and results, a few of 9 KB. */
export const LongRun: Story = { args: { events: LONG_RUN } };

/** The largest log the server keeps: 2000 events. Only the rows near the view are drawn. */
export const WorstCase: Story = {
  args: { events: WORST_CASE },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    const log = view.getByRole('log');
    await waitFor(() =>
      expect(log.scrollHeight - log.scrollTop - log.clientHeight).toBeLessThanOrEqual(24),
    );
    await expect(log.querySelectorAll('[data-seq]').length).toBeLessThan(120);
  },
};

function Streaming() {
  const [count, setCount] = useState(360);
  useEffect(() => {
    const timer = setInterval(() => setCount((n) => (n < 2000 ? n + 1 : n)), 50);
    return () => clearInterval(timer);
  }, []);
  return <RunLogView events={WORST_CASE.slice(0, count)} status="open" loaded />;
}

/** A long run arriving at 20 events a second, for the measurements. */
export const StreamingLongRun: Story = { render: () => <Streaming /> };
