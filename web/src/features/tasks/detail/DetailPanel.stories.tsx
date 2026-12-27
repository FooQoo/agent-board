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

/**
 * The row under the title reads the state, then the assigned agent, shown and not chosen here. The
 * first row keeps only the number, the epic label, and the preview, archive and close buttons.
 */
export const AgentRow: Story = {
  args: {
    task: sampleCard({
      id: 9,
      assignee: 'ai',
      assignedAgent: { id: 'A-2', name: 'Parser agent' },
    }),
  },
  play: async ({ canvasElement }) => {
    const meta = canvasElement.querySelector('.detail__meta') as HTMLElement;
    const state = meta.querySelector('.status-label');
    const agent = meta.querySelector('.card-agent');
    expect(meta.querySelectorAll('.status-label')).toHaveLength(1);
    expect(state?.compareDocumentPosition(agent as Node) ?? 0).toBe(
      Node.DOCUMENT_POSITION_FOLLOWING,
    );
    expect(agent?.getAttribute('title')).toBe('Parser agent');
    expect(within(meta).queryByRole('button')).toBeNull();
    expect(canvasElement.querySelector('.detail .assignee-label')).toBeNull();
    // The toolbar stays inside the header, clear of the close button.
    const toolbar = canvasElement.querySelector('.detail__toolbar')?.getBoundingClientRect();
    const close = canvasElement.querySelector('.detail__close')?.getBoundingClientRect();
    expect((toolbar?.right ?? 0) <= (close?.left ?? 0) + 1).toBe(true);
  },
};

export const AgentRowPhone: Story = {
  ...AgentRow,
  globals: { width: 'phone-320', locale: 'ja', mode: 'dark' },
};

/** A person's card: the state and a person's icon, with no agent. */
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
  play: async ({ canvasElement, args }) => {
    const top = canvasElement.querySelector('.detail__top') as HTMLElement;
    await userEvent.click(within(top).getByRole('button', { name: 'PARSER' }));
    expect(args.onOpenEpic).toHaveBeenCalledWith('PARSER');
  },
};

export const EpicLabelInFirstRowNarrowJapaneseDark: Story = {
  ...EpicLabelInFirstRow,
  globals: { width: 'desktop-900', locale: 'ja', mode: 'dark' },
  play: async ({ canvasElement }) => {
    const top = canvasElement.querySelector('.detail__top') as HTMLElement;
    const id = top.querySelector('.detail__id')?.getBoundingClientRect();
    const toolbar = top.querySelector('.detail__toolbar')?.getBoundingClientRect();
    expect((id?.right ?? 0) <= (toolbar?.left ?? 0) + 0.5).toBe(true);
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
 * While an agent works on the card, the conditions and the archive button are greyed out and
 * disabled; the full-screen preview still opens.
 */
export const RunningCardLocked: Story = {
  args: { task: RUNNING_CARD },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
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
    expect(view.getByRole('button', { name: 'タスクをアーカイブ' })).toBeDisabled();
  },
};
