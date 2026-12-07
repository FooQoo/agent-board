import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, within } from 'storybook/test';
import { answerJsonRoutes } from '../../../.storybook/support/msw';
import { EpicUsageSection, EpicUsageView } from './EpicUsage';
import { TaskUsageSection, TaskUsageView } from './TaskUsage';
import type { EpicUsage, TaskUsage, Usage } from './types';

const usage = (
  tokens: Pick<Usage['tokens'], 'input' | 'output' | 'cacheRead' | 'cacheWrite'>,
  costs: Usage['costs'] = [],
  unrecordedAttempts = 0,
): Usage => ({
  tokens: { ...tokens, thought: 0, total: Object.values(tokens).reduce((a, b) => a + b, 0) },
  costs,
  recordedAttempts: 1,
  unrecordedAttempts,
});

const WITH_COST = usage({ input: 8200, output: 2100, cacheRead: 41000, cacheWrite: 3300 }, [
  { amount: 0.42, currency: 'USD' },
]);
const TOKENS_ONLY = usage({ input: 12400, output: 3800, cacheRead: 0, cacheWrite: 0 });

const RECORDED: TaskUsage = {
  usage: sumOf(WITH_COST, TOKENS_ONLY),
  runs: [
    { run: 1, workId: 41, startedAt: '2026-11-20T01:00:00Z', usage: WITH_COST },
    { run: 2, workId: 42, startedAt: '2026-11-21T02:00:00Z', usage: TOKENS_ONLY },
  ],
};
const PARTLY: TaskUsage = {
  usage: { ...WITH_COST, unrecordedAttempts: 1 },
  runs: [
    { run: 1, workId: 41, startedAt: '2026-11-20T01:00:00Z', usage: WITH_COST },
    { run: 2, workId: 42, startedAt: '2026-11-21T02:00:00Z', usage: null },
  ],
};
const NOTHING: TaskUsage = {
  usage: null,
  runs: [{ run: 1, workId: 41, startedAt: '2026-11-20T01:00:00Z', usage: null }],
};
const EPIC: EpicUsage = {
  total: usage({ input: 43000, output: 11000, cacheRead: 160000, cacheWrite: 9000 }, [
    { amount: 1.87, currency: 'USD' },
    { amount: 40, currency: 'credits' },
  ]),
  cards: usage({ input: 39000, output: 9500, cacheRead: 142000, cacheWrite: 8400 }, [
    { amount: 1.68, currency: 'USD' },
  ]),
  run: usage({ input: 4000, output: 1500, cacheRead: 18000, cacheWrite: 600 }, [
    { amount: 0.19, currency: 'USD' },
    { amount: 40, currency: 'credits' },
  ]),
  cardCount: 3,
};

function sumOf(a: Usage, b: Usage): Usage {
  return usage(
    {
      input: a.tokens.input + b.tokens.input,
      output: a.tokens.output + b.tokens.output,
      cacheRead: a.tokens.cacheRead + b.tokens.cacheRead,
      cacheWrite: a.tokens.cacheWrite + b.tokens.cacheWrite,
    },
    [{ amount: 0.42, currency: 'USD' }],
  );
}

const ready = <T,>(data: T) => ({ status: 'ready' as const, data, refreshFailed: false });

const meta = {
  title: 'Shared/Usage/Sections',
  component: TaskUsageView,
  parameters: { layout: 'padded' },
  decorators: [
    (Story) => (
      <div style={{ maxWidth: 560 }}>
        <Story />
      </div>
    ),
  ],
  args: { state: ready(RECORDED) },
} satisfies Meta<typeof TaskUsageView>;

export default meta;
type Story = StoryObj<typeof meta>;

/** Tokens and the cost the provider reported, with the runs behind them in a closed disclosure. */
export const RecordedWithCost: Story = {
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await expect(view.getAllByText(/\$0\.42/)[0]).toBeInTheDocument();
    await expect(view.getByText('Per run (2)')).toBeInTheDocument();
  },
};

/** A provider that reports no cost: tokens only, and nothing is estimated. */
export const TokensOnly: Story = {
  args: {
    state: ready({
      usage: TOKENS_ONLY,
      runs: [{ run: 1, workId: 41, startedAt: '2026-11-20T01:00:00Z', usage: TOKENS_ONLY }],
    }),
  },
};

/** One run reported nothing: the total says so, and the run reads Not recorded. */
export const PartlyRecorded: Story = {
  args: { state: ready(PARTLY) },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await expect(view.getByText(/not recorded for 1 of 2 runs/)).toBeInTheDocument();
  },
};

/** Every run reported nothing. */
export const NotRecorded: Story = { args: { state: ready(NOTHING) } };

/** A card that never ran draws nothing at all. */
export const NeverRan: Story = {
  args: { state: ready({ usage: null, runs: [] }) },
  play: async ({ canvasElement }) => {
    await expect(canvasElement.textContent).toBe('');
  },
};

export const LoadFailed: Story = {
  args: { state: { status: 'error' }, onRetry: fn() },
  play: async ({ canvasElement }) => {
    await expect(
      within(canvasElement).getByRole('button', { name: 'Try again' }),
    ).toBeInTheDocument();
  },
};

export const PhoneRecordedJapaneseDark: Story = {
  args: { state: ready(PARTLY) },
  parameters: { storyFrame: 'monitor' as const },
  globals: { width: 'phone-375', locale: 'ja', mode: 'dark' },
};

export const RecordedJapaneseLight: Story = {
  args: { state: ready(RECORDED) },
  globals: { locale: 'ja', mode: 'light' },
};

/** The section reads the card's usage from the server while its tab is shown. */
export const TaskSectionReads: Story = {
  render: () => <TaskUsageSection projectId="p1" taskId={8} active refreshKey={1} />,
  beforeEach: () => answerJsonRoutes({ '/api/projects/:projectId/tasks/:taskId/usage': RECORDED }),
  play: async ({ canvasElement }) => {
    await expect((await within(canvasElement).findAllByText(/\$0\.42/))[0]).toBeInTheDocument();
  },
};

/** An epic: the total with its cards and its own run; two currencies stay apart. */
export const EpicSplit: Story = {
  render: () => <EpicUsageView state={ready(EPIC)} />,
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await expect(view.getByText('Cards (3)')).toBeInTheDocument();
    await expect(view.getByText('Epic run')).toBeInTheDocument();
  },
};

export const EpicSplitPhoneJapaneseDark: Story = {
  render: () => <EpicUsageView state={ready(EPIC)} />,
  parameters: { storyFrame: 'monitor' as const },
  globals: { width: 'phone-375', locale: 'ja', mode: 'dark' },
};

export const EpicSectionReads: Story = {
  render: () => <EpicUsageSection projectId="p1" epicId="E-1" />,
  beforeEach: () => answerJsonRoutes({ '/api/projects/:projectId/epics/:epicId/usage': EPIC }),
  play: async ({ canvasElement }) => {
    await expect(await within(canvasElement).findByText('Epic run')).toBeInTheDocument();
  },
};
