import type { Meta, StoryObj } from '@storybook/react-vite';
import { useEffect, useState } from 'react';
import { expect, userEvent, waitFor, within } from 'storybook/test';
import { RunLogView } from './RunLogView';
import { realisticEvents } from './runLogFixtures';
import { CHAT_EVENTS, CHAT_LOCALS, CHAT_NOTES, SAMPLE_EVENTS, manyEvents } from './runLogSamples';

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
    await userEvent.click(view.getAllByRole('button', { name: /Grep/ })[0] as HTMLElement);
    const output = view.getAllByRole('group', { name: 'Output' })[0] as HTMLElement;
    await expect(output.textContent?.split('\n')).toHaveLength(6);
    await userEvent.click(view.getByRole('button', { name: /Show all/ }));
    await expect(output.textContent?.split('\n')).toHaveLength(24);
    await userEvent.click(view.getByRole('button', { name: 'Show less' }));
    await expect(output.textContent?.split('\n')).toHaveLength(6);
  },
};

/** A line the board wrote itself, such as a warning about a provider's settings. */
export const WarningLine: Story = {
  args: {
    events: [
      {
        seq: 0,
        kind: 'status',
        status: 'warning',
        detail: 'Example Agent is registered with --yolo.',
      },
      ...CHAT_EVENTS.slice(0, 4),
    ],
  },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await expect(view.getByText(/registered with --yolo/)).toBeVisible();
    await expect(view.getByText('Warning')).toBeVisible();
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
  const [count, setCount] = useState(12);
  return (
    <>
      <button type="button" onClick={() => setCount((n) => n + 3)}>
        Add three steps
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
    await userEvent.click(view.getByRole('button', { name: 'Add three steps' }));
    const jump = await view.findByRole('button', { name: /new/ });
    await userEvent.click(jump);
    await waitFor(() => expect(view.queryByRole('button', { name: /new/ })).toBeNull());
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

const CHAT = {
  events: CHAT_EVENTS,
  notes: CHAT_NOTES,
  locals: CHAT_LOCALS,
  live: true,
};

/** Notes in every stage: seen, delivered live, queued, sending and refused (with retry). */
export const DeliveryStages: Story = {
  args: CHAT,
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await expect(await view.findByText('Seen by the agent')).toBeInTheDocument();
    await expect(view.getByText('Delivered live')).toBeInTheDocument();
    await expect(view.getByText('Queued')).toBeInTheDocument();
    await expect(view.getByText('Sending')).toBeInTheDocument();
    await expect(view.getByRole('button', { name: 'Retry' })).toBeInTheDocument();
    await userEvent.click(view.getAllByRole('button', { name: /before.png/ })[0] as HTMLElement);
    await expect(await within(document.body).findByRole('dialog')).toBeInTheDocument();
  },
};

/** The agent is working: its last message is plain text, and the activity indicator shows. */
export const AgentWorking: Story = {
  args: { ...CHAT, locals: [] },
  play: async ({ canvasElement }) => {
    await expect(
      await within(canvasElement).findByText('The agent is working'),
    ).toBeInTheDocument();
  },
};

/** The turn is over: the last message is Markdown and nothing says the agent works. */
export const TurnEnded: Story = {
  args: {
    ...CHAT,
    locals: [],
    events: [...CHAT_EVENTS.slice(0, 7), { seq: 7, kind: 'status', status: 'turn_ended' }],
  },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await expect(await view.findByText('run button')).toBeInTheDocument();
    await expect(view.queryByText('The agent is working')).toBeNull();
  },
};

export const ToolGroupFailed: Story = {
  args: { ...CHAT, locals: [], notes: [], live: false },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    const group = (await view.findAllByRole('button', { name: /tool calls/ }))[0] as HTMLElement;
    await expect(group).toHaveAttribute('aria-expanded', 'false');
    await userEvent.click(group);
    await expect(group).toHaveAttribute('aria-expanded', 'true');
    await expect(view.getAllByText('Failed').length).toBeGreaterThan(1);
  },
};

const PHONE_VIEW = {
  parameters: { storyFrame: 'monitor' as const },
  globals: { width: 'phone-375' },
};
export const PhoneDeliveryStages: Story = { ...PHONE_VIEW, args: CHAT };
export const DeliveryStagesJapaneseDark: Story = {
  args: CHAT,
  globals: { locale: 'ja', mode: 'dark' },
};
export const PhoneDeliveryStagesJapaneseDark: Story = {
  parameters: PHONE_VIEW.parameters,
  args: CHAT,
  globals: { width: 'phone-375', locale: 'ja', mode: 'dark' },
};
