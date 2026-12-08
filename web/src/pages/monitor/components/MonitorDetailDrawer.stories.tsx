import type { Meta, StoryObj } from '@storybook/react-vite';
import { useMemo, useState } from 'react';
import { expect, userEvent, waitFor, within } from 'storybook/test';
import type { MonitorDetailTab, MonitorReadResolvers } from '../contracts';
import { withMonitorFixtureData } from '../fixture-provider';
import { createMonitorFixture, createMonitorFixtureProps, type MonitorFixture } from '../mock';
import type { FixtureAdapterOptions } from '../mock-adapter';
import { PlanContext, PlanSheetHost } from '@/features/versions';
import { MonitorDetailDrawer } from './MonitorDetailDrawer';

const meta = {
  title: 'Pages/Monitor/Components/MonitorDetailDrawer',
  component: DrawerStory,
  parameters: { storyFrame: 'monitor' },
} satisfies Meta<typeof DrawerStory>;

type Story = StoryObj<typeof meta>;

const IMAGE = `data:image/svg+xml;utf8,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" width="640" height="360"><rect width="640" height="360" fill="#9ab"/></svg>',
)}`;

const resolvers: MonitorReadResolvers = {
  attachmentUrl: () => IMAGE,
  epicAttachmentUrl: () => IMAGE,
};

const DIAGRAM = '```mermaid\nflowchart LR\n  A[Todo] --> B[Doing] --> C[Done]\n```\n';
const imageId = (index: number) => String(index).padStart(32, '0');

/** A long document with diagrams, a table, code, and images: the load the drawer must carry. */
function heavyBlocks() {
  return Array.from({ length: 40 }, (_, index) => [
    {
      kind: 'markdown' as const,
      text: `## Section ${index + 1}\n\nA paragraph with **bold**, \`code\`, and a [link](#section-1) that wraps over several lines of a narrow phone screen.\n`,
    },
    {
      kind: 'markdown' as const,
      text: '| Column | Value |\n| --- | --- |\n| one | 1 |\n| two | 2 |\n',
    },
    index % 10 === 0
      ? { kind: 'mermaid' as const, text: DIAGRAM }
      : { kind: 'markdown' as const, text: '```ts\nconst answer = 42;\n```\n' },
    ...(index < 6
      ? [{ kind: 'markdown' as const, text: `![image ${index}](attachment:${imageId(index)})\n` }]
      : []),
  ]).flat();
}

function DrawerStory({
  heavy = false,
  retryWait = false,
  startOpen = true,
  human = false,
  agent = false,
  plan = false,
  unplanned = false,
  longTitle = false,
  options = {},
}: {
  /** The screen plans versions: the fourth row of the header holds the planned-version tag. */
  plan?: boolean;
  /** With `plan`, the card has no planned version: its tag says Unplanned. */
  unplanned?: boolean;
  /** The title wraps over several lines. */
  longTitle?: boolean;
  heavy?: boolean;
  /** The card is a person's. */
  human?: boolean;
  /** The card has an assigned agent, whose chooser shows in the row under the title. */
  agent?: boolean;
  /** The card's run waits to be tried again: the longest state the head line shows. */
  retryWait?: boolean;
  startOpen?: boolean;
  options?: FixtureAdapterOptions;
}) {
  const [tab, setTab] = useState<MonitorDetailTab>('description');
  const [open, setOpen] = useState(startOpen);
  const { fixture, item } = useMemo(() => {
    const value: MonitorFixture = createMonitorFixture();
    const first = value.tasks.get(1);
    if (first) {
      first.summary.title = 'Mobile drawer example';
      if (heavy) first.blocks = heavyBlocks();
      if (plan && !unplanned) first.summary.plannedVersion = 'v1.8.0';
      if (longTitle) {
        first.summary.title =
          'Mobile drawer example with a long title that wraps over several lines of a narrow phone';
      }
      if (agent) first.summary.assignedAgent = { id: 'A-1', name: 'Parser agent' };
      if (human) {
        first.summary.assignee = 'human';
        first.summary.assignedAgent = undefined;
      }
      if (retryWait) {
        first.summary.id = 1037;
        first.summary.agentStatus = 'paused';
        first.summary.runState = {
          state: 'paused',
          reason: 'retry_wait',
          since: null,
          retryAt: new Date(new Date().setHours(8, 58, 0, 0)).toISOString(),
          startable: false,
          source: 'scheduler',
        };
      }
    }
    return { fixture: value, item: createMonitorFixtureProps(value).todo[0] };
  }, [heavy, retryWait, human, plan, agent, unplanned, longTitle]);
  if (!item) return null;
  return withMonitorFixtureData(
    fixture,
    <>
      <button type="button" onClick={() => setOpen(true)}>
        Open details
      </button>
      <PlanContext.Provider
        value={plan ? { versions: ['v1.8.0', 'v1.9.0', 'v2.0.0'], release: 'v1.8.0' } : null}
      >
        <PlanSheetHost>
          <MonitorDetailDrawer
            item={item}
            open={open}
            tab={tab}
            onOpenChange={setOpen}
            onSwitchClose={() => setOpen(false)}
            onTabChange={setTab}
            resolvers={resolvers}
          />
        </PlanSheetHost>
      </PlanContext.Provider>
    </>,
    options,
  );
}

export default meta;

/** The drawer shows its frame at once and mounts only the active tab; each tab reads what it needs. */
export const FourTabs: Story = {
  play: async () => {
    const dialog = within(await within(document.body).findByRole('dialog'));
    const tabs = dialog.getAllByRole('tab');
    await expect(tabs).toHaveLength(5);
    await expect(tabs[0]).toHaveAttribute('aria-selected', 'true');
    await expect(await dialog.findByText('Work')).toBeInTheDocument();
    await userEvent.click(dialog.getByRole('tab', { name: /History/ }));
    await expect(await dialog.findByText('Created task in Todo.')).toBeInTheDocument();
    await userEvent.click(dialog.getByRole('tab', { name: 'Epic' }));
    await expect(await dialog.findByText('Epic body text')).toBeInTheDocument();
  },
};

/** An epic read error stays visible in the epic tab and can be tried again. */
export const EpicError: Story = {
  args: { options: { failEpic: true } },
  play: async () => {
    const dialog = within(await within(document.body).findByRole('dialog'));
    await userEvent.click(dialog.getByRole('tab', { name: 'Epic' }));
    await expect(await dialog.findByText('Could not load the details')).toBeInTheDocument();
    await expect(dialog.getByRole('button', { name: 'Retry' })).toBeEnabled();
  },
};

/** The body is still being read: the frame is shown and the body is a placeholder. */
export const LoadingDetail: Story = {
  args: { options: { detailDelayMs: 600_000 } },
  play: async () => {
    const dialog = within(await within(document.body).findByRole('dialog'));
    await expect(dialog.getAllByRole('tab')).toHaveLength(5);
    await expect(await dialog.findByRole('status', { name: 'Loading details…' })).toBeVisible();
  },
};

/** Part of the body has arrived; a note says more will follow. */
export const ArrivingDetail: Story = {
  args: { options: { stallAfter: 4 } },
  play: async () => {
    const dialog = within(await within(document.body).findByRole('dialog'));
    // The body and the conditions tabs both show the document while it arrives (the neighbour is drawn too).
    await expect((await dialog.findAllByText(/Still receiving this document/))[0]).toBeVisible();
    await expect(await dialog.findByText('Work')).toBeInTheDocument();
  },
};

/** The body could not be read: the frame stays and the error offers a retry. */
export const DetailFailure: Story = {
  args: { options: { failDetail: true } },
  play: async () => {
    const dialog = within(await within(document.body).findByRole('dialog'));
    await expect(await dialog.findByRole('alert')).toBeVisible();
    await expect(dialog.getByRole('button', { name: 'Retry' })).toBeEnabled();
    await expect(dialog.getAllByRole('tab')).toHaveLength(5);
  },
};

/** A long document with diagrams and images, closed at start: the case to open and close repeatedly. */
export const HeavyContent: Story = {
  args: { heavy: true, startOpen: false },
  play: async ({ canvasElement }) => {
    await userEvent.click(within(canvasElement).getByRole('button', { name: 'Open details' }));
    const dialog = within(await within(document.body).findByRole('dialog'));
    await expect(await dialog.findByText('Section 1')).toBeInTheDocument();
    await expect((await dialog.findAllByRole('img')).length).toBeGreaterThanOrEqual(1);
  },
};

/** The header pads both sides alike: the text starts as far from the left edge as the close icon ends from the right. */
async function expectEvenHeaderPadding() {
  const sheet = await within(document.body).findByRole('dialog');
  const identity = sheet.querySelector('.mobile-drawer__identity');
  const icon = sheet.querySelector('.mobile-drawer__close svg');
  const close = sheet.querySelector('.mobile-drawer__close');
  if (!identity || !icon || !close) throw new Error('The header is missing its parts.');
  const box = sheet.getBoundingClientRect();
  const left = identity.getBoundingClientRect().left - box.left;
  const right = box.right - icon.getBoundingClientRect().right;
  await expect(Math.abs(left - right)).toBeLessThan(1.5);
  await expect(close.getBoundingClientRect().right).toBeLessThanOrEqual(box.right);
}

export const HeaderPaddingEven: Story = {
  globals: { width: 'phone-390' },
  play: expectEvenHeaderPadding,
};

export const HeaderPaddingEvenNarrowJapaneseDark: Story = {
  globals: { width: 'phone-320', locale: 'ja', mode: 'dark' },
  play: expectEvenHeaderPadding,
};

/**
 * The first row holds the id and the epic label; the row under the title holds one state, then the
 * agent and the run button. A long state wraps the row instead of covering its neighbours. The sheet
 * is fixed to the window, which the test runner keeps wide, so the heading is held to the width it has
 * on the phone (the window less the header padding and the close button).
 */
function expectHeadLineApart(phoneWidth: number) {
  return async () => {
    const sheet = await within(document.body).findByRole('dialog');
    const heading = sheet.querySelector('.mobile-drawer__heading') as HTMLElement;
    const identity = sheet.querySelector('.mobile-drawer__identity') as HTMLElement;
    const meta = sheet.querySelector('.monitor-detail-drawer__meta') as HTMLElement;
    if (window.innerWidth > phoneWidth) heading.style.maxWidth = `${phoneWidth - 80}px`;
    await waitFor(() => expect(identity).toBeVisible());
    await expect(identity.scrollWidth).toBeLessThanOrEqual(identity.clientWidth);
    await expect(identity.querySelector('[data-epic-label]')).not.toBeNull();
    await expect(meta.querySelectorAll('.status-label')).toHaveLength(1);
    await expect(sheet.querySelector('.mobile-drawer__header .assignee-label')).toBeNull();
    const row = heading.getBoundingClientRect();
    const boxes = [...meta.children].map((child) => child.getBoundingClientRect());
    for (const [index, box] of boxes.entries()) {
      await expect(box.right).toBeLessThanOrEqual(row.right + 0.5);
      const next = boxes[index + 1];
      // The next item starts after this one on the same line, or on a line below it.
      if (next) await expect(next.left >= box.right || next.top >= box.bottom).toBe(true);
    }
  };
}

/** A person's card: the row under the title is the state and the person's icon, nothing else. */
export const PersonCard: Story = {
  args: { human: true },
  globals: { width: 'phone-390' },
  play: async () => {
    const sheet = await within(document.body).findByRole('dialog');
    const meta = sheet.querySelector('.monitor-detail-drawer__meta') as HTMLElement;
    await expect([...meta.children].map((child) => child.getAttribute('class'))).toEqual([
      expect.stringContaining('status-label'),
      expect.stringContaining('assignee-label'),
    ]);
  },
};

export const PersonCardJapaneseDark: Story = {
  args: { human: true },
  globals: { width: 'phone-390', locale: 'ja', mode: 'dark' },
};

/**
 * The header's rows, top to bottom: the number and epic, the title, the state with the agent and the
 * run button, then the planned-version tag alone in a fourth row. The tag sits there whether it says
 * Unplanned or a version, and however the title wraps. The sheet is fixed to the window, which the
 * test runner keeps wide, so the heading is held to the width it has on the phone.
 */
function expectPlanFourthRow(phoneWidth: number, shown: string) {
  return async () => {
    const sheet = await within(document.body).findByRole('dialog');
    const heading = sheet.querySelector('.mobile-drawer__heading') as HTMLElement;
    if (window.innerWidth > phoneWidth) heading.style.maxWidth = `${phoneWidth - 32}px`;
    const plan = sheet.querySelector('.monitor-detail-drawer__plan') as HTMLElement;
    await waitFor(() => expect(plan.querySelector('.ver-tag-pick')).not.toBeNull());
    await expect(plan.querySelector('.ver-tag-pick')).toHaveAccessibleName(shown);
    const meta = sheet.querySelector('.monitor-detail-drawer__meta') as HTMLElement;
    await expect(meta.querySelector('.ver-tag-pick')).toBeNull();
    const rows = [...heading.children];
    await expect(rows.map((row) => row.className)).toEqual([
      'mobile-drawer__identity',
      'mobile-drawer__title',
      'monitor-detail-drawer__meta',
      'monitor-detail-drawer__plan',
    ]);
    const boxes = rows.map((row) => row.getBoundingClientRect());
    const [first, , , last] = boxes as [DOMRect, DOMRect, DOMRect, DOMRect];
    for (const [index, box] of boxes.entries()) {
      const next = boxes[index + 1];
      if (next) await expect(next.top).toBeGreaterThanOrEqual(box.bottom - 0.5);
    }
    // The tag starts at the left edge of the header, like the rows above it.
    const tag = plan.querySelector('.ver-tag-pick') as HTMLElement;
    await expect(tag.getBoundingClientRect().left).toBeCloseTo(first.left, 0);
    // The tabs follow under the header.
    const tabs = sheet.querySelector('[role="tablist"]') as HTMLElement;
    await expect(tabs.getBoundingClientRect().top).toBeGreaterThanOrEqual(last.bottom);
  };
}

export const PlanFourthRow: Story = {
  args: { plan: true, agent: true },
  globals: { width: 'phone-390' },
  play: expectPlanFourthRow(390, 'Planned version: v1.8.0'),
};

export const PlanFourthRowUnplanned: Story = {
  args: { plan: true, unplanned: true, agent: true },
  globals: { width: 'phone-390' },
  play: expectPlanFourthRow(390, 'Planned version: Unplanned'),
};

export const PlanFourthRowNarrowLongTitleJapaneseDark: Story = {
  args: { plan: true, unplanned: true, agent: true, longTitle: true },
  globals: { width: 'phone-320', locale: 'ja', mode: 'dark' },
  play: expectPlanFourthRow(320, '予定バージョン: 未定'),
};

export const PlanFourthRowNarrowLongTitle: Story = {
  args: { plan: true, agent: true, longTitle: true },
  globals: { width: 'phone-320' },
  play: expectPlanFourthRow(320, 'Planned version: v1.8.0'),
};

/**
 * The fourth row of the header is the card's planned-version tag. Tapping it closes the card
 * detail and opens a sheet of the project's versions, newest first, with Unplanned at the end.
 * Closing that sheet does not bring the card detail back.
 */
export const PlannedVersionTag: Story = {
  args: { plan: true },
  globals: { width: 'phone-390' },
  play: async () => {
    const body = within(document.body);
    const sheet = within(await body.findByRole('dialog', { name: 'Mobile drawer example' }));
    await userEvent.click(sheet.getByRole('button', { name: 'Planned version: v1.8.0' }));
    const rows = await body.findAllByRole('radio');
    await expect(rows.map((row) => row.textContent)).toEqual([
      'v2.0.0',
      'v1.9.0',
      expect.stringContaining('v1.8.0'),
      'Unplanned',
    ]);
    await expect(body.getByRole('radio', { name: /v1\.8\.0/ })).toHaveAttribute(
      'aria-checked',
      'true',
    );
    await waitFor(() =>
      expect(body.queryByRole('dialog', { name: 'Mobile drawer example' })).toBeNull(),
    );
    const chooser = within(await body.findByRole('dialog', { name: 'Planned version' }));
    await userEvent.click(chooser.getByRole('button', { name: 'Close' }));
    await waitFor(() => expect(body.queryByRole('dialog')).toBeNull());
  },
};

/**
 * The row under the title: the agent is a chooser button, with the down arrow inside at the right
 * end. The planned version in the row below is the card's tag alone, with no frame or arrow around it.
 */
async function expectChoosersAlike() {
  const sheet = await within(document.body).findByRole('dialog');
  const meta = sheet.querySelector('.monitor-detail-drawer__meta') as HTMLElement;
  const planRow = sheet.querySelector('.monitor-detail-drawer__plan') as HTMLElement;
  await waitFor(() => expect(planRow.querySelector('.ver-tag-pick')).not.toBeNull());
  const agent = meta.querySelector<HTMLElement>('.picker-button') as HTMLElement;
  const style = getComputedStyle(agent);
  await expect(style.borderTopStyle).toBe('solid');
  await expect(style.borderTopWidth).toBe('1px');
  const arrow = agent.querySelector('.picker-button__chevron') as SVGElement;
  const box = agent.getBoundingClientRect();
  await expect(arrow.getBoundingClientRect().right).toBeLessThanOrEqual(box.right);
  await expect(arrow.getBoundingClientRect().right).toBeGreaterThan(box.right - 16);
  const plan = planRow.querySelector('.ver-tag-pick') as HTMLElement;
  await expect(plan.classList.contains('picker-button')).toBe(false);
  await expect(plan.querySelector('.picker-button__chevron')).toBeNull();
  await expect(getComputedStyle(plan).borderTopStyle).toBe('none');
  const tag = plan.querySelector('.ver-tag') as HTMLElement;
  await expect(plan.getBoundingClientRect().height).toBeCloseTo(
    tag.getBoundingClientRect().height,
    0,
  );
  // The title spans the header: the close button sits in the first row, not beside the title.
  const header = sheet.querySelector('.mobile-drawer__header') as HTMLElement;
  const title = sheet.querySelector('.mobile-drawer__title') as HTMLElement;
  const close = sheet.querySelector('.mobile-drawer__close') as HTMLElement;
  const identity = sheet.querySelector('.mobile-drawer__identity') as HTMLElement;
  await expect(
    header.getBoundingClientRect().right - title.getBoundingClientRect().right,
  ).toBeCloseTo(16, 0);
  // The number and the epic label end before the close button: the first row leaves it room.
  const closeBox = close.getBoundingClientRect();
  for (const part of identity.children) {
    await expect(part.getBoundingClientRect().right).toBeLessThanOrEqual(closeBox.left);
  }
}

export const HeaderChoosersAlike: Story = {
  args: { plan: true, agent: true },
  globals: { width: 'phone-390' },
  play: expectChoosersAlike,
};

export const HeaderChoosersAlikeNarrowJapaneseDark: Story = {
  args: { plan: true, agent: true },
  globals: { width: 'phone-320', locale: 'ja', mode: 'dark' },
  play: expectChoosersAlike,
};

export const PlannedVersionTagJapaneseDark: Story = {
  args: { plan: true },
  globals: { width: 'phone-390', locale: 'ja', mode: 'dark' },
};

/** The epic label in the first row opens the epic tab. */
export const EpicLabelOpensEpicTab: Story = {
  globals: { width: 'phone-390' },
  play: async () => {
    const sheet = await within(document.body).findByRole('dialog');
    const label = sheet.querySelector('.mobile-drawer__identity [data-epic-label]') as HTMLElement;
    await userEvent.click(label);
    await expect(within(sheet).getByRole('tab', { name: 'Epic' })).toHaveAttribute(
      'aria-selected',
      'true',
    );
  },
};

export const HeadLineRetryWait: Story = {
  args: { retryWait: true },
  globals: { width: 'phone-390' },
  play: expectHeadLineApart(390),
};

export const HeadLineRetryWaitJapaneseDark: Story = {
  args: { retryWait: true },
  globals: { width: 'phone-390', locale: 'ja', mode: 'dark' },
  play: expectHeadLineApart(390),
};

export const HeadLineRetryWaitNarrow: Story = {
  args: { retryWait: true },
  globals: { width: 'phone-320', locale: 'ja' },
  play: expectHeadLineApart(320),
};
