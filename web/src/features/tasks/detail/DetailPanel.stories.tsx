import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, userEvent, waitFor, within } from 'storybook/test';
import {
  FIXED_NOW,
  makeEpic,
  makeProject,
  makeTask,
  SAMPLE_IMAGE_URL,
} from '../../../../.storybook/support/fixtures';
import { detailData } from '../../../../.storybook/support/detailData';
import {
  answerJsonPost,
  answerJsonRoutes,
  answerJsonRoutesAfter,
} from '../../../../.storybook/support/msw';
import { storyRunButton } from '../../../../.storybook/support/runSlots';
import { DetailPanel } from './DetailPanel';

// The card's attachment is listed but its picture URL is the product's, which Stories do not reach.
// A missing picture is therefore the state these Stories show, as the card shows it when it is gone.
const ATTACHMENT = '0123456789abcdef0123456789abcdef';
const PROJECT = makeProject();
const EPIC = makeEpic({ id: 'e1a2b3c4d5e6f708192a3b4c5d6e7f80', name: 'Sample epic' });

const DESCRIPTION = `Intro paragraph for the card.

## Background

The parser keeps the typed text. See ![Sample chart](attachment:${ATTACHMENT}).

## Steps

| Step | Result |
|---|---|
| Parse | ok |
| Save | ok |

## Flow

\`\`\`mermaid
flowchart TD
  Start --> Finish
\`\`\``;

const meta = {
  title: 'Task/Detail/DetailPanel',
  component: DetailPanel,
  decorators: [detailData],
  args: {
    projectId: PROJECT.id,
    task: sampleCard(),
    onClose: fn(),
    onRemove: fn(async () => true),
    renderRunButton: storyRunButton,
  },
} satisfies Meta<typeof DetailPanel>;

function sampleCard(overrides: Parameters<typeof makeTask>[0] = { id: 7 }) {
  return makeTask({
    title: 'Parser notes',
    description: DESCRIPTION,
    attachments: [
      {
        id: ATTACHMENT,
        name: 'sample-chart.png',
        mediaType: 'image/png',
        size: 512,
        createdAt: FIXED_NOW,
      },
    ],
    ...overrides,
  });
}

const CONDITIONS = [
  { id: 'AC-1', text: 'Parser handles empty input', done: true },
  { id: 'AC-2', text: 'Errors are shown in the dialog', done: true },
  { id: 'AC-3', text: 'Retry keeps the typed text', done: true },
  { id: 'AC-4', text: 'Saved order is kept', done: false },
  { id: 'AC-5', text: 'Locale switch updates the labels', done: false },
];

export default meta;
type Story = StoryObj<typeof meta>;

/** Before a card is chosen, the panel asks for one. */
export const NoCard: Story = {
  args: { task: null },
  play: async ({ canvasElement }) => {
    expect(
      within(canvasElement).getByText('Select a task to see its details.'),
    ).toBeInTheDocument();
  },
};

/** A card as the board shows it: header, status, the description as chapters and image attachments. */
export const Card: Story = {
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    expect(view.getByRole('heading', { name: 'Parser notes' })).toBeInTheDocument();
    await waitFor(
      () => expect(view.getByRole('heading', { name: 'Background' })).toBeInTheDocument(),
      { timeout: 10000 },
    );
    await waitFor(
      () =>
        expect(
          canvasElement.querySelector('.md-mermaid:not(.md-mermaid--loading) svg'),
        ).not.toBeNull(),
      {
        timeout: 10000,
      },
    );
    expect(canvasElement.querySelector('.md-scroll table')).not.toBeNull();
    expect(canvasElement.querySelector('.detail-attachments')).not.toBeNull();
    expect(canvasElement.querySelector('.detail-evidence')).toBeNull();
  },
};

/** A Todo card that waits for an earlier card of its epic: the badge sits with the statuses. */
export const CardWaitingForItsTurn: Story = {
  args: { task: sampleCard({ id: 9, taskStatus: 'todo', waitingFor: 7 }) },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    expect(await view.findByText('Waiting for its turn')).toBeInTheDocument();
    expect(view.getByText('after #7')).toBeInTheDocument();
  },
};

const RETRY_WAIT = sampleCard({
  id: 1037,
  taskStatus: 'doing',
  agentStatus: 'paused',
  runState: {
    state: 'paused',
    reason: 'retry_wait',
    since: null,
    retryAt: new Date(new Date().setHours(8, 58, 0, 0)).toISOString(),
    startable: false,
    source: 'scheduler',
  },
});

/** The state chips stay inside the panel and wrap when a long state (a retry time) needs the room. */
async function expectMetaInside(canvasElement: HTMLElement) {
  const meta = canvasElement.querySelector('.detail__meta') as HTMLElement;
  await waitFor(() => expect(meta.querySelector('[data-reason="retry_wait"]')).not.toBeNull());
  const row = meta.getBoundingClientRect();
  for (const chip of meta.children) {
    await expect(chip.getBoundingClientRect().right).toBeLessThanOrEqual(row.right + 0.5);
  }
}

/** A card whose run waits to be tried again, in Japanese and dark, on the PC. */
export const CardRetryWaitJapaneseDark: Story = {
  args: { task: RETRY_WAIT },
  globals: { locale: 'ja', mode: 'dark' },
  play: async ({ canvasElement }) => expectMetaInside(canvasElement),
};

/** The same at the narrowest PC width (a tablet held sideways), in English. */
export const CardRetryWaitNarrowPc: Story = {
  args: { task: RETRY_WAIT },
  globals: { width: 'desktop-900' },
  play: async ({ canvasElement }) => expectMetaInside(canvasElement),
};

/** Owned attachment URLs resolve for both Markdown images and the card's attachment list. */
export const AttachmentAvailable: Story = {
  args: { attachmentUrl: () => SAMPLE_IMAGE_URL },
  play: async ({ canvasElement }) => {
    await waitFor(() => {
      const pictures = canvasElement.querySelectorAll<HTMLImageElement>(
        '.detail-attachments img, .md__image-picture',
      );
      expect(pictures.length).toBeGreaterThan(0);
      expect([...pictures].every((picture) => picture.naturalWidth > 0)).toBe(true);
    });
  },
};

/** The same card on a phone: the table scrolls inside its frame and the actions stay in the header. */
export const CardPhone: Story = {
  globals: { width: 'phone-390' },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    expect(view.getByRole('heading', { name: 'Parser notes' })).toBeInTheDocument();
    expect(canvasElement.querySelector('.detail__close')).not.toBeNull();
  },
};

/** A draft: the banner says agents cannot work on it until it is finalized. */
export const Draft: Story = {
  args: { task: sampleCard({ id: 8, draft: 'human' }), onPreview: fn() },
  play: async ({ canvasElement, args }) => {
    const view = within(canvasElement);
    expect(canvasElement.querySelector('.detail__draft')).not.toBeNull();

    for (const tab of [/^Description/, /^Conditions/, /^History/, /^Epic/]) {
      await userEvent.click(view.getByRole('tab', { name: tab }));
      await userEvent.click(view.getByRole('button', { name: 'Open full screen (task)' }));
      expect(args.onPreview).toHaveBeenLastCalledWith(args.task);
    }
    expectActionIconSpacing(canvasElement);
  },
};

/** A draft on a phone: its Preview, archive, and close actions keep equal spacing. */
export const DraftPhone: Story = {
  args: { task: sampleCard({ id: 8, draft: 'human' }) },
  globals: { width: 'phone-390' },
  play: async ({ canvasElement }) => {
    expect(canvasElement.querySelector('.detail__draft')).not.toBeNull();
    expectActionIconSpacing(canvasElement);
  },
};

/** The Preview button, the archive icon and the close icon sit with the same gap between them. */
function expectActionIconSpacing(canvasElement: HTMLElement) {
  const controls = [
    ...canvasElement.querySelectorAll<HTMLElement>('.detail__toolbar > button, .detail__close'),
  ];
  expect(controls).toHaveLength(3);
  const [first, second, third] = controls.map((control) => control.getBoundingClientRect());
  if (first === undefined || second === undefined || third === undefined) {
    throw new Error('Expected three actions');
  }
  expect(Math.abs(second.left - first.right - (third.left - second.right))).toBeLessThan(0.1);
}

/** The archive view, where a restore failed: the failure is shown above the body. */
export const ArchivedRestoreFailed: Story = {
  args: { archived: true, restoreFailed: true, onRestore: fn() },
  play: async ({ canvasElement }) => {
    expect(within(canvasElement).getByRole('alert')).toHaveTextContent(
      'Could not restore the task. Try again.',
    );
  },
};

/** The format defects of this card's files are shown; the defects of other cards are not. */
export const Problems: Story = {
  args: {
    problems: [
      {
        file: `projects/${PROJECT.id}/tasks/7/TASK.md`,
        field: 'acceptance',
        reason: 'the id is repeated',
      },
      { file: 'projects/other/tasks/9/TASK.md', field: '', reason: 'another card' },
    ],
  },
  play: async ({ canvasElement }) => {
    const alert = within(canvasElement).getByRole('alert');
    expect(alert).toHaveTextContent('the id is repeated');
    expect(canvasElement.textContent).not.toContain('another card');
  },
};

/** A card whose frontmatter cannot be read: the body says so and the reason is listed. */
export const Unreadable: Story = {
  args: {
    task: sampleCard({ id: 7, acceptanceError: true }),
    problems: [
      {
        file: `projects/${PROJECT.id}/tasks/7/TASK.md`,
        field: 'acceptance',
        reason: 'invalid YAML',
      },
    ],
  },
  play: async ({ canvasElement }) => {
    expect(within(canvasElement).getByRole('status')).toHaveTextContent(
      'Acceptance conditions cannot be read',
    );
    expect(canvasElement.textContent).toContain('invalid YAML');
  },
};

/** The history tab lists the card's events in order. */
export const TabHistory: Story = {
  play: async ({ canvasElement }) => {
    await userEvent.click(within(canvasElement).getByRole('tab', { name: /^History/ }));
    expect(
      canvasElement.querySelector('.detail__viewport:not([hidden], [aria-hidden="true"])')
        ?.textContent,
    ).toContain('Created task in Todo.');
  },
};

/** The conditions tab shows the card's completion conditions read-only, with their count. */
export const TabConditions: Story = {
  args: { task: sampleCard({ id: 7, acceptance: CONDITIONS }) },
  play: async ({ canvasElement }) => {
    await userEvent.click(within(canvasElement).getByRole('tab', { name: 'Conditions' }));
    const panel = canvasElement.querySelector(
      '.detail__viewport:not([hidden], [aria-hidden="true"])',
    );
    expect(panel?.querySelectorAll('.acceptance-view__item').length).toBe(5);
    expect(panel?.textContent).toContain('3 / 5');
  },
};

/** The epic tab shows the card's epic once the project's epics are known. */
export const TabEpicReady: Story = {
  args: {
    task: sampleCard({ id: 7, epic: { id: EPIC.id, name: EPIC.name, color: EPIC.color } }),
    epics: [EPIC],
  },
  play: async ({ canvasElement }) => {
    await userEvent.click(within(canvasElement).getByRole('tab', { name: 'Epic' }));
    await waitFor(() =>
      expect(
        canvasElement.querySelector('.detail__viewport:not([hidden], [aria-hidden="true"])')
          ?.textContent,
      ).toContain('A synthetic epic for Stories.'),
    );
  },
};

/** While the epics load, the epic tab says so. */
export const TabEpicLoading: Story = {
  args: {
    task: sampleCard({ id: 7, epic: { id: EPIC.id, name: EPIC.name, color: EPIC.color } }),
    epics: undefined,
  },
  play: async ({ canvasElement }) => {
    await userEvent.click(within(canvasElement).getByRole('tab', { name: 'Epic' }));
    expect(
      canvasElement
        .querySelector('.detail__viewport:not([hidden], [aria-hidden="true"])')
        ?.querySelector('[role="status"][aria-label="Loading the epic…"]'),
    ).not.toBeNull();
  },
};

/** When the epics cannot be read, the tab offers to try again. */
export const TabEpicFailed: Story = {
  args: {
    task: sampleCard({ id: 7, epic: { id: EPIC.id, name: EPIC.name, color: EPIC.color } }),
    epicsFailed: true,
    onRetryEpics: fn(),
  },
  play: async ({ canvasElement, args }) => {
    const view = within(canvasElement);
    await userEvent.click(view.getByRole('tab', { name: 'Epic' }));
    expect(view.getByRole('alert')).toHaveTextContent('The epic could not be read.');
    await userEvent.click(view.getByRole('button', { name: 'Try again' }));
    expect(args.onRetryEpics).toHaveBeenCalledTimes(1);
  },
};

/** A card without an epic says so on the epic tab. */
export const TabEpicNone: Story = {
  play: async ({ canvasElement }) => {
    await userEvent.click(within(canvasElement).getByRole('tab', { name: 'Epic' }));
    const notice = canvasElement.querySelector(
      '.detail__viewport:not([hidden], [aria-hidden="true"]) .detail__empty',
    );
    expect(notice?.textContent).toContain('This task belongs to no epic.');
    expect(notice && getComputedStyle(notice).fontSize).toBe('13px');
  },
};

/** The frame and the tabs are shown at once; the text is a skeleton until the first part arrives. */
export const DocumentLoading: Story = {
  parameters: { detailFixture: { stallAfter: 1 } },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    // The panel starts reading in an effect, so the skeleton is waited for, not assumed.
    expect(
      await view.findByRole('heading', { level: 2, name: 'Parser notes' }),
    ).toBeInTheDocument();
    expect(
      await view.findByRole('tab', { name: 'Description', selected: true }),
    ).toBeInTheDocument();
    expect(await view.findByRole('status', { name: 'Loading details…' })).toBeInTheDocument();
  },
};

/** While the text is still arriving, the start of it is shown with a note. */
export const DocumentPartial: Story = {
  parameters: { detailFixture: { stallAfter: 4 } },
  play: async ({ canvasElement }) => {
    await waitFor(() =>
      expect(canvasElement.querySelector('.detail-state__partial')).not.toBeNull(),
    );
    expect(canvasElement.textContent).toContain('Intro paragraph for the card.');
  },
};

/** When the text cannot be read, the tab says so and offers to try again. */
export const DocumentFailed: Story = {
  parameters: { detailFixture: { failDetail: true } },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    expect(await view.findByRole('alert')).toBeInTheDocument();
    expect(view.getByRole('button', { name: 'Retry' })).toBeInTheDocument();
  },
};

/** A card with no text says so. */
export const DocumentEmpty: Story = {
  args: { task: makeTask({ id: 9, title: 'Nothing written yet', description: '', body: '' }) },
  play: async ({ canvasElement }) => {
    expect(await within(canvasElement).findByText('No description.')).toBeInTheDocument();
  },
};

/** The history tab reads the log only when it is opened; a failed read offers to try again. */
export const HistoryFailed: Story = {
  parameters: { detailFixture: { failDetail: true } },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await userEvent.click(view.getByRole('tab', { name: /^History/ }));
    expect(await view.findByRole('alert')).toBeInTheDocument();
  },
};

/** An agent with a tool, so the card can be run, and a card with no run yet. */
function answerRunRequests() {
  answerJsonRoutes({
    '/api/projects/:projectId/agents': {
      agents: [
        {
          id: 'A-2',
          name: 'Parser agent',
          roles: { planning: false, execution: true },
          tool: 'claude-code',
          maxSessions: 3,
          archivedAt: null,
          connection: null,
        },
      ],
    },
    '/api/projects/:projectId/tasks/:taskId/run': {
      state: 'none',
      workId: null,
      endedAt: null,
      exitCode: null,
      deniedTools: [],
    },
  });
}

/** Lets the button's own read of the run state finish, so no request is left for after the Story ends. */
const runStateRead = () => new Promise((resolve) => setTimeout(resolve, 300));

/**
 * The row under the title reads the state, the assigned agent, then the run button. The first row keeps
 * only the number, the epic label, and the preview, archive and close buttons; no robot icon shows.
 */
export const AgentRow: Story = {
  args: {
    task: sampleCard({
      id: 9,
      assignee: 'ai',
      assignedAgent: { id: 'A-2', name: 'Parser agent' },
    }),
  },
  beforeEach: answerRunRequests,
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    const run = await view.findByRole('button', { name: 'Run now' });
    await runStateRead();
    const meta = canvasElement.querySelector('.detail__meta') as HTMLElement;
    const state = meta.querySelector('.status-label');
    const agent = meta.querySelector('.task-agent');
    expect(meta.querySelectorAll('.status-label')).toHaveLength(1);
    expect(state?.compareDocumentPosition(agent as Node) ?? 0).toBe(
      Node.DOCUMENT_POSITION_FOLLOWING,
    );
    expect(agent?.compareDocumentPosition(run) ?? 0).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
    expect(meta.contains(run)).toBe(true);
    expect(canvasElement.querySelector('.detail__toolbar .task-agent-run')).toBeNull();
    expect(canvasElement.querySelector('.detail .assignee-label')).toBeNull();
    // The toolbar stays inside the header, clear of the close button.
    const toolbar = canvasElement.querySelector('.detail__toolbar')?.getBoundingClientRect();
    const close = canvasElement.querySelector('.detail__close')?.getBoundingClientRect();
    expect((toolbar?.right ?? 0) <= (close?.left ?? 0) + 1).toBe(true);
  },
};

/** A person's card: the state and a person's icon, with no agent and no run button. */
export const PersonRow: Story = {
  args: { task: sampleCard({ id: 9, assignee: 'human', taskStatus: 'todo' }) },
  play: async ({ canvasElement }) => {
    const meta = canvasElement.querySelector('.detail__meta') as HTMLElement;
    expect([...meta.children].map((child) => child.getAttribute('class'))).toEqual([
      expect.stringContaining('status-label'),
      expect.stringContaining('assignee-label'),
    ]);
  },
};

export const PersonRowJapaneseDark: Story = {
  ...PersonRow,
  globals: { locale: 'ja', mode: 'dark' },
};

/** A card of an epic shows the epic label beside its number; choosing it opens the epic. */
export const EpicLabelInFirstRow: Story = {
  args: {
    task: sampleCard({
      id: 9,
      assignee: 'ai',
      assignedAgent: { id: 'A-2', name: 'Parser agent' },
      epic: { id: 'PARSER', name: 'Parser', color: '#6d5bd0' },
    }),
    onOpenEpic: fn(),
    renderEpicLabel: (epic) => (
      <span className="detail__epic-label" style={{ background: epic.color, color: '#fff' }}>
        {epic.id}
      </span>
    ),
  },
  beforeEach: answerRunRequests,
  play: async ({ canvasElement, args }) => {
    const top = canvasElement.querySelector('.detail__top') as HTMLElement;
    await userEvent.click(within(top).getByRole('button', { name: 'PARSER' }));
    expect(args.onOpenEpic).toHaveBeenCalledWith('PARSER');
    await runStateRead();
  },
};

export const EpicLabelInFirstRowNarrowJapaneseDark: Story = {
  ...EpicLabelInFirstRow,
  globals: { width: 'desktop-900', locale: 'ja', mode: 'dark' },
  play: async ({ canvasElement }) => {
    await runStateRead();
    const top = canvasElement.querySelector('.detail__top') as HTMLElement;
    const id = top.querySelector('.detail__id')?.getBoundingClientRect();
    const toolbar = top.querySelector('.detail__toolbar')?.getBoundingClientRect();
    expect((id?.right ?? 0) <= (toolbar?.left ?? 0) + 0.5).toBe(true);
  },
};

/** The epic of a card, with its run as the server tells it. */
function answerEpicRun(run: Record<string, unknown>) {
  answerRunRequests();
  answerJsonRoutes({
    '/api/projects/:projectId/epics/:epicId/run': {
      state: 'idle',
      stop: null,
      currentTaskId: null,
      remainingTaskIds: [9, 10],
      agentId: 'A-2',
      hasRun: false,
      ...run,
    },
  });
}

const EPIC_CARD = sampleCard({
  id: 9,
  assignee: 'ai',
  assignedAgent: { id: 'A-2', name: 'Parser agent' },
  epic: { id: 'PARSER', name: 'Parser', color: '#6d5bd0' },
});

/** A card of an epic that never ran: the button is Run epic, as wide as the log button. */
export const EpicCardRunEpic: Story = {
  args: { task: EPIC_CARD },
  beforeEach: () => answerEpicRun({}),
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    const run = await view.findByRole('button', { name: 'Run epic' });
    await runStateRead();
    expect(run).toBeEnabled();
    expect(view.queryByRole('button', { name: 'Execution log' })).toBeNull();
  },
};

export const EpicCardRunEpicPhone: Story = {
  ...EpicCardRunEpic,
  globals: { width: 'phone-320', locale: 'ja', mode: 'dark' },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    expect(await view.findByRole('button', { name: /エピック実行/ })).toBeEnabled();
    await runStateRead();
  },
};

/** Lets the held read of the epic's run answer; set by `holdEpicRun`. */
let releaseEpicRun = () => {};

/** The epic's run answers only when the Story lets it, as on a slow network. */
function holdEpicRun() {
  answerRunRequests();
  const held = new Promise<void>((resolve) => {
    releaseEpicRun = resolve;
  });
  answerJsonRoutesAfter(held, {
    '/api/projects/:projectId/epics/:epicId/run': {
      state: 'idle',
      stop: null,
      currentTaskId: null,
      remainingTaskIds: [9, 10],
      agentId: 'A-2',
      hasRun: false,
    },
  });
}

const boxOf = (element: Element | null) => {
  const box = element?.getBoundingClientRect();
  return { top: box?.top ?? -1, height: box?.height ?? -1, left: box?.left ?? -1 };
};

/**
 * While the epic's run is read, Run epic does not show: Loading holds its place. When the read
 * answers, Run epic takes the same place, and nothing below it moves.
 */
export const EpicCardRunEpicLoading: Story = {
  args: { task: EPIC_CARD },
  beforeEach: () => holdEpicRun(),
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    const loading = await view.findByRole('button', { name: /Loading…|読み込み中…/ });
    await runStateRead();
    expect(view.queryByRole('button', { name: /Run epic|エピック実行/ })).toBeNull();
    const held = boxOf(loading);
    const tabs = boxOf(canvasElement.querySelector('[role="tablist"]'));
    releaseEpicRun();
    const run = await view.findByRole('button', { name: /Run epic|エピック実行/ });
    const shown = boxOf(run);
    expect(shown.top).toBeCloseTo(held.top, 0);
    expect(shown.left).toBeCloseTo(held.left, 0);
    expect(shown.height).toBeCloseTo(held.height, 0);
    expect(boxOf(canvasElement.querySelector('[role="tablist"]')).top).toBeCloseTo(tabs.top, 0);
  },
};

export const EpicCardRunEpicLoadingJapanese: Story = {
  ...EpicCardRunEpicLoading,
  globals: { locale: 'ja', mode: 'dark' },
};

export const EpicCardRunEpicLoadingPhone: Story = {
  ...EpicCardRunEpicLoading,
  globals: { width: 'phone-320', locale: 'ja', mode: 'dark' },
};

export const EpicCardRunEpicLoadingPhoneEnglish: Story = {
  ...EpicCardRunEpicLoading,
  globals: { width: 'phone-320', locale: 'en', mode: 'light' },
};

/** A later card of the same epic also reads Run epic: any of its cards starts the whole epic. */
export const EpicLaterCardRunEpic: Story = {
  args: { task: { ...EPIC_CARD, id: 10 } },
  beforeEach: () => answerEpicRun({}),
  globals: { locale: 'ja', mode: 'dark' },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    expect(await view.findByRole('button', { name: /エピック実行/ })).toBeEnabled();
    await runStateRead();
  },
};

/** While the epic runs, its cards show the log button again. */
export const EpicRunningShowsLog: Story = {
  args: { task: EPIC_CARD },
  beforeEach: () => answerEpicRun({ state: 'running', currentTaskId: 9, hasRun: true }),
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    expect(await view.findByRole('button', { name: 'Execution log' })).toBeEnabled();
    await runStateRead();
    expect(view.queryByRole('button', { name: 'Run epic' })).toBeNull();
  },
};

/** The epic of a card that never ran, while the card runs alone (sent with `mv --force`). */
function answerCardRunningAlone() {
  answerEpicRun({});
  answerJsonRoutes({
    '/api/projects/:projectId/tasks/:taskId/run': {
      state: 'running',
      workId: 'w1',
      endedAt: null,
      exitCode: null,
      deniedTools: [],
    },
  });
}

/**
 * A card of an epic that never ran, running alone: the button is the log, not Run epic, and it
 * opens the card's own log.
 */
export const EpicCardRunningAloneShowsLog: Story = {
  args: { task: { ...EPIC_CARD, taskStatus: 'doing', agentStatus: 'running' } },
  beforeEach: answerCardRunningAlone,
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    const log = await view.findByRole('button', { name: 'Execution log' });
    await runStateRead();
    expect(log).toBeEnabled();
    expect(log).toHaveAttribute('data-run-state', 'running');
    expect(view.queryByRole('button', { name: 'Run epic' })).toBeNull();
  },
};

export const EpicCardRunningAloneShowsLogPhone: Story = {
  ...EpicCardRunningAloneShowsLog,
  globals: { width: 'phone-320', locale: 'ja', mode: 'dark' },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    expect(await view.findByRole('button', { name: /実行ログ/ })).toBeEnabled();
    await runStateRead();
    expect(view.queryByRole('button', { name: /エピック実行/ })).toBeNull();
  },
};

const BUG_CARD = sampleCard({
  id: 9,
  assignee: 'ai',
  assignedAgent: { id: 'A-2', name: 'Parser agent' },
  epic: { id: 'BUG', name: 'Bug', color: '#d0453b' },
});

/**
 * A card of the BUG epic runs on its own, as a card outside an epic does: the button is Run now,
 * even when the epic has run as a whole before.
 */
export const OpenEndedEpicCardRunNow: Story = {
  args: { task: BUG_CARD },
  beforeEach: () => answerEpicRun({ state: 'stopped', hasRun: true }),
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    expect(await view.findByRole('button', { name: 'Run now' })).toBeEnabled();
    await runStateRead();
    expect(view.queryByRole('button', { name: 'Run epic' })).toBeNull();
  },
};

export const OpenEndedEpicCardRunNowPhone: Story = {
  args: {
    task: { ...BUG_CARD, epic: { id: 'ENHANCEMENT', name: 'Enhancement', color: '#3b7dd0' } },
  },
  beforeEach: () => answerEpicRun({}),
  globals: { width: 'phone-320', locale: 'ja', mode: 'dark' },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    expect(await view.findByRole('button', { name: /今すぐ実行/ })).toBeEnabled();
    await runStateRead();
    expect(view.queryByRole('button', { name: /エピック実行/ })).toBeNull();
  },
};

export const AgentRowPhone: Story = {
  ...AgentRow,
  globals: { width: 'phone-320', locale: 'ja', mode: 'dark' },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    const run = await view.findByRole('button', { name: /今すぐ実行/ });
    await runStateRead();
    const agent = canvasElement.querySelector('.detail__meta .task-agent');
    expect(agent?.compareDocumentPosition(run) ?? 0).toBe(Node.DOCUMENT_POSITION_FOLLOWING);
  },
};

const RUNNING_CARD = sampleCard({
  id: 9,
  assignee: 'ai',
  assignedAgent: { id: 'A-2', name: 'Parser agent' },
  taskStatus: 'doing',
  agentStatus: 'running',
  acceptance: CONDITIONS,
});

/**
 * While an agent works on the card, the conditions, the agent and the archive button are greyed out
 * and disabled; the log and the full-screen preview still open.
 */
export const RunningCardLocked: Story = {
  args: { task: RUNNING_CARD },
  beforeEach: () => {
    answerRunRequests();
    answerJsonRoutes({
      '/api/projects/:projectId/tasks/:taskId/run': {
        state: 'running',
        workId: 'w1',
        endedAt: null,
        exitCode: null,
        deniedTools: [],
      },
    });
  },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    expect(await view.findByRole('button', { name: 'Execution log' })).toBeEnabled();
    await runStateRead();
    const agent = canvasElement.querySelector<HTMLButtonElement>('.detail__meta .task-agent');
    expect(agent).toBeDisabled();
    expect(agent?.title).toBe("Can't change this while an agent is working.");
    const archive = view.getByRole('button', { name: 'Archive task' });
    expect(archive).toBeDisabled();
    expect(view.getByRole('button', { name: 'Open full screen (task)' })).toBeEnabled();
    await userEvent.click(view.getByRole('tab', { name: 'Conditions' }));
    const panel = canvasElement.querySelector(
      '.detail__viewport:not([hidden], [aria-hidden="true"])',
    );
    const boxes = panel?.querySelectorAll('[role="checkbox"]') ?? [];
    expect(boxes.length).toBe(5);
    for (const box of boxes) expect(box).toBeDisabled();
    expect(panel?.querySelector('.acceptance-tab')?.getAttribute('title')).toBe(
      "Can't change this while an agent is working.",
    );
  },
};

export const RunningCardLockedPhone: Story = {
  ...RunningCardLocked,
  globals: { width: 'phone-320', locale: 'ja', mode: 'dark' },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    expect(await view.findByRole('button', { name: '実行ログ' })).toBeEnabled();
    await runStateRead();
    expect(canvasElement.querySelector('.detail__meta .task-agent')).toBeDisabled();
    expect(view.getByRole('button', { name: 'タスクをアーカイブ' })).toBeDisabled();
  },
};

const ENDED_CARD = sampleCard({
  id: 13,
  assignee: 'ai',
  assignedAgent: { id: 'A-2', name: 'Parser agent with a rather long name' },
  taskStatus: 'doing',
  agentStatus: 'idle',
});

/** A run that ended without finishing the card, stopped on a long list of denied tools. */
function answerEndedRun() {
  answerRunRequests();
  answerJsonRoutes({
    '/api/projects/:projectId/tasks/:taskId/run': {
      state: 'ended',
      workId: 3,
      endedAt: 1,
      exitCode: 0,
      deniedTools: ['Bash', 'Edit', 'Write', 'WebFetch', 'mcp__playwright__browser_navigate'],
    },
  });
}

/**
 * The run's note goes on a line of its own under the agent and the button and wraps inside the
 * panel; the agent does not run into the button, and the button keeps its label whole.
 */
async function expectNoteUnderRow(canvasElement: HTMLElement, role: 'status' | 'alert') {
  const meta = canvasElement.querySelector('.detail__meta') as HTMLElement;
  const note = await within(meta).findByRole(role);
  const button = meta.querySelector('.task-agent-run > button:not(.task-agent)') as HTMLElement;
  const agent = meta.querySelector('.task-agent') as HTMLElement;
  const row = meta.getBoundingClientRect();
  const box = note.getBoundingClientRect();
  expect(box.right).toBeLessThanOrEqual(row.right + 0.5);
  expect(box.top).toBeGreaterThanOrEqual(button.getBoundingClientRect().bottom - 0.5);
  expect(agent.getBoundingClientRect().right).toBeLessThanOrEqual(
    button.getBoundingClientRect().left + 0.5,
  );
  expect(button.scrollWidth).toBeLessThanOrEqual(button.clientWidth);
  expect(button.getBoundingClientRect().right).toBeLessThanOrEqual(row.right + 0.5);
}

/** A long note on how the run ended, on the PC in Japanese. */
export const RunNoteLongJapanese: Story = {
  args: { task: ENDED_CARD },
  globals: { locale: 'ja' },
  beforeEach: answerEndedRun,
  play: async ({ canvasElement }) => {
    await runStateRead();
    await expectNoteUnderRow(canvasElement, 'status');
  },
};

/** The same at the narrowest PC width, in English and dark. */
export const RunNoteLongNarrowPcDark: Story = {
  ...RunNoteLongJapanese,
  globals: { width: 'desktop-900', mode: 'dark' },
};

/** Why a start failed, in red, wraps under the agent and the button the same way. */
export const RunStartFailedNote: Story = {
  args: { task: sampleCard({ ...ENDED_CARD, id: 14 }) },
  globals: { locale: 'ja' },
  beforeEach: () => {
    answerRunRequests();
    answerJsonPost(
      '/api/projects/:projectId/tasks/:taskId/run',
      {
        error:
          'エージェントの接続が見つからないため開始できませんでした。エージェント設定で接続を確かめてから、もう一度実行してください。',
      },
      409,
    );
  },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await userEvent.click(await view.findByRole('button', { name: /今すぐ実行/ }));
    await expectNoteUnderRow(canvasElement, 'alert');
  },
};

/** A done card with a recorded run keeps the Execution log button in its header. */
export const DoneCardWithRun: Story = {
  args: {
    task: sampleCard({
      id: 11,
      taskStatus: 'done',
      assignee: 'ai',
      assignedAgent: { id: 'A-2', name: 'Parser agent' },
    }),
  },
  beforeEach: () => {
    answerJsonRoutes({
      '/api/projects/:projectId/tasks/:taskId/run': {
        state: 'ended',
        workId: 3,
        endedAt: 1,
        exitCode: 0,
        deniedTools: [],
        savedSession: true,
      },
    });
  },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    const log = await view.findByRole('button', { name: 'Execution log' });
    expect(log).toBeEnabled();
    await runStateRead();
    expect(view.queryByRole('button', { name: 'Run now' })).toBeNull();
    // The agent, which cannot change on a done card, keeps the chooser's room before the button.
    const agent = canvasElement.querySelector('.detail__meta .task-agent') as HTMLElement;
    const name = agent.querySelector('span:not(.agent-avatar)') as HTMLElement;
    expect(agent.classList.contains('task-agent--static')).toBe(true);
    expect(log.getBoundingClientRect().left - name.getBoundingClientRect().right).toBeGreaterThan(
      12,
    );
    expect(agent.getBoundingClientRect().height).toBeCloseTo(log.getBoundingClientRect().height, 0);
  },
};

export const DoneCardWithRunJapaneseDark: Story = {
  ...DoneCardWithRun,
  globals: { locale: 'ja', mode: 'dark' },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    expect(await view.findByRole('button', { name: '実行ログ' })).toBeEnabled();
    await runStateRead();
  },
};

/**
 * The header's first row, the title and the row under it are spaced alike, and the agent's chooser
 * is an outline button as tall as the run button beside it, with its down arrow inside at the right.
 */
async function expectEvenHeader(canvasElement: HTMLElement) {
  const view = within(canvasElement);
  const run = await view.findByRole('button', { name: /Run now|今すぐ実行/ });
  await runStateRead();
  const top = canvasElement.querySelector('.detail__top') as HTMLElement;
  const title = canvasElement.querySelector('.detail__title') as HTMLElement;
  const meta = canvasElement.querySelector('.detail__meta') as HTMLElement;
  const above = title.getBoundingClientRect().top - top.getBoundingClientRect().bottom;
  const below = meta.getBoundingClientRect().top - title.getBoundingClientRect().bottom;
  expect(above).toBeCloseTo(below, 0);
  const chooser = meta.querySelector('.picker-button') as HTMLElement;
  const style = getComputedStyle(chooser);
  expect(style.borderTopStyle).toBe('solid');
  expect(chooser.getBoundingClientRect().height).toBeCloseTo(run.getBoundingClientRect().height, 0);
  const arrow = chooser.querySelector('.picker-button__chevron') as SVGElement;
  expect(arrow.getBoundingClientRect().right).toBeLessThanOrEqual(
    chooser.getBoundingClientRect().right,
  );
  expect(chooser.getBoundingClientRect().right).toBeLessThanOrEqual(
    run.getBoundingClientRect().left,
  );
  expect(meta.getBoundingClientRect().right).toBeLessThanOrEqual(
    (canvasElement.querySelector('.detail') as HTMLElement).getBoundingClientRect().right,
  );
}

export const HeaderEvenSpacing: Story = {
  ...AgentRow,
  play: async ({ canvasElement }) => expectEvenHeader(canvasElement),
};

export const HeaderEvenSpacingNarrowPcJapaneseDark: Story = {
  ...AgentRow,
  globals: { locale: 'ja', mode: 'dark', width: 'desktop-900' },
  play: async ({ canvasElement }) => expectEvenHeader(canvasElement),
};

/** A done card with no recorded run hides the Execution log button. */
export const DoneCardWithoutRun: Story = {
  args: {
    task: sampleCard({
      id: 12,
      taskStatus: 'done',
      assignee: 'ai',
      assignedAgent: { id: 'A-2', name: 'Parser agent' },
    }),
  },
  beforeEach: answerRunRequests,
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await runStateRead();
    expect(view.queryByRole('button', { name: 'Execution log' })).toBeNull();
    expect(view.queryByRole('button', { name: 'Run now' })).toBeNull();
  },
};
