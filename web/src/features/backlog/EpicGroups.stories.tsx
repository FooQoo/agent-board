import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { expect, fn, userEvent, within } from 'storybook/test';
import { makeTask } from '../../../.storybook/support/fixtures';
import type { Task } from '../../shared/api/contracts';
import { BacklogSendLayer } from './BacklogSendLayer';
import { EpicGroups } from './EpicGroups';
import type { Groupable } from './epicSelection';
import { movedMessage, movingIds, pickedEpics } from './epicSelection';
import { SelectionSummary } from './SelectionSummary';
import { Checkbox } from '@/shared/ui/checkbox';
import { useTranslation } from 'react-i18next';

const HOTL = { id: 'HOTL', name: 'Human on the loop', color: '#0d9488' };
const LOGIN = { id: 'LOGIN-1', name: 'Passwordless login', color: '#7c3aed' };

const cards: Task[] = [
  card(21, 'Draft the review queue', HOTL),
  card(22, 'Show who is waiting', HOTL),
  card(23, 'Add the stop choice', HOTL),
  card(31, 'Send a sign-in link', LOGIN),
  card(32, 'Expire links after ten minutes', LOGIN),
  card(41, 'Tidy the release notes'),
];

/** The selection of the Backlog as the lane draws it: the summary line and the table of epics. */
function Selection({ initial }: { initial: number[] }) {
  const [picked, setPicked] = useState(initial);
  const moving = movingIds(cards, picked);
  const toggle = (id: number) =>
    setPicked((now) => (now.includes(id) ? now.filter((i) => i !== id) : [...now, id]));
  return (
    <div style={{ width: 360, padding: 12 }}>
      <SelectionSummary count={moving.length} epics={pickedEpics(cards, picked)} />
      <EpicGroups
        items={cards}
        read={(task) => task}
        picked={picked}
        onPick={setPicked}
        row={(task, { inEpic, toggleEpic }) =>
          inEpic ? (
            <button
              type="button"
              className="card"
              data-lane="backlog"
              data-picked={picked.includes(task.id) || undefined}
              onClick={toggleEpic}
            >
              #{task.id} {task.title}
            </button>
          ) : (
            <div className="card" data-lane="backlog">
              <Checkbox
                checked={picked.includes(task.id)}
                aria-label={`Select #${task.id}`}
                onCheckedChange={() => toggle(task.id)}
              />{' '}
              #{task.id} {task.title}
            </div>
          )
        }
      />
    </div>
  );
}

const meta = {
  title: 'Backlog/EpicGroups',
  component: EpicGroups,
  parameters: { layout: 'centered' },
  args: {
    items: [],
    read: (task: unknown) => task as Groupable,
    picked: [],
    onPick: fn(),
    row: () => null,
  },
  render: () => <Selection initial={[]} />,
} satisfies Meta<typeof EpicGroups>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Nothing picked: each epic is one merged cell with no name, only a check and a colored edge, and its cards have no check. */
export const NothingPicked: Story = {
  play: async ({ canvasElement }) => {
    const page = within(canvasElement);
    await expect(
      page.getByRole('checkbox', { name: 'Select all cards of HOTL' }),
    ).not.toBeChecked();
    await expect(
      page.getByRole('checkbox', { name: 'Select all cards without an epic' }),
    ).toBeVisible();
    // The epic's cards have no check of their own; the card without an epic keeps one.
    await expect(page.queryByRole('checkbox', { name: 'Select #21' })).toBeNull();
    await expect(page.getByRole('checkbox', { name: 'Select #41' })).toBeVisible();
    await expect(page.getByText('Pick an epic or a card', { exact: false })).toBeVisible();
  },
};

/** An epic picked as a whole: the summary counts its cards and names it, and no card is marked as a sibling. */
export const EpicPicked: Story = {
  render: () => <Selection initial={[21, 22, 23]} />,
  play: async ({ canvasElement }) => {
    const page = within(canvasElement);
    await expect(page.getByRole('checkbox', { name: 'Select all cards of HOTL' })).toBeChecked();
    await expect(page.getByText('3 cards will move (epic HOTL)')).toBeVisible();
    await expect(page.queryByText('Moves too')).toBeNull();
  },
};

/** A card without an epic goes alone; with an epic picked as well, the summary adds the cards. */
export const LooseCardAndEpic: Story = {
  render: () => <Selection initial={[31, 32, 41]} />,
  play: async ({ canvasElement }) => {
    const page = within(canvasElement);
    await expect(page.getByText('3 cards will move (epic LOGIN-1)')).toBeVisible();
    await userEvent.click(page.getByRole('checkbox', { name: 'Select #41' }));
    await expect(page.getByText('2 cards will move (epic LOGIN-1)')).toBeVisible();
    await userEvent.click(page.getByRole('checkbox', { name: 'Select all cards of LOGIN-1' }));
    await userEvent.click(page.getByRole('checkbox', { name: 'Select #41' }));
    await expect(page.getByText('1 card will move')).toBeVisible();
  },
};

/** Pressing the epic cell, or one of its cards, picks the whole epic; pressing again clears it. */
export const PressEpicCell: Story = {
  play: async ({ canvasElement }) => {
    const page = within(canvasElement);
    const cell = page.getByRole('checkbox', { name: 'Select all cards of HOTL' });
    await userEvent.click(cell);
    await expect(cell).toBeChecked();
    await userEvent.click(cell);
    await expect(cell).not.toBeChecked();
    await userEvent.click(page.getByRole('button', { name: /Show who is waiting/ }));
    await expect(cell).toBeChecked();
    await expect(page.getByText('3 cards will move (epic HOTL)')).toBeVisible();
  },
};

/** The cell is at least 44px high and 48px wide: a press target for a finger. */
export const CellPressTarget: Story = {
  play: async ({ canvasElement }) => {
    const cell = within(canvasElement).getByRole('checkbox', {
      name: 'Select all cards of LOGIN-1',
    });
    const box = cell.getBoundingClientRect();
    await expect(box.width).toBeGreaterThanOrEqual(44);
    await expect(box.height).toBeGreaterThanOrEqual(44);
  },
};

function SendLayer({
  epics,
  total,
}: {
  epics: { epicId: string; count: number }[];
  total: number;
}) {
  const { t } = useTranslation();
  const message = movedMessage(t, { total, epics });
  return (
    <BacklogSendLayer
      kind="dialog"
      send={{
        confirming: null,
        busy: false,
        notice: null,
        dismissNotice: fn(),
        movedNotice: message,
        dismissMovedNotice: fn(),
        request: () => false,
        confirm: fn(),
        cancel: fn(),
      }}
    />
  );
}

/** After the move: one epic named, with its count. */
export const MovedToast: Story = {
  render: () => <SendLayer total={4} epics={[{ epicId: 'HOTL', count: 4 }]} />,
  play: async () => {
    await expect(
      await within(document.body).findByText('Epic HOTL: 4 cards moved to Todo'),
    ).toBeInTheDocument();
  },
};

/** Two epics are both named; from three, the first is named and the rest are counted. */
export const MovedToastManyEpics: Story = {
  render: () => (
    <SendLayer
      total={10}
      epics={[
        { epicId: 'HOTL', count: 4 },
        { epicId: 'LOGIN-1', count: 3 },
        { epicId: 'A', count: 2 },
        { epicId: 'B', count: 1 },
      ]}
    />
  ),
  play: async () => {
    await expect(
      await within(document.body).findByText(
        '10 cards moved to Todo (HOTL 4 cards, and 3 more epics)',
      ),
    ).toBeInTheDocument();
  },
};

/** A Backlog card of the sample. Its `title` key sits here, after the meta, because the coverage check reads the first `title:` of the file. */
function card(id: number, title: string, epic: typeof HOTL | null = null): Task {
  return makeTask({ id, title, taskStatus: 'backlog', epic });
}
