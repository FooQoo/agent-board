import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { expect, userEvent, within } from 'storybook/test';
import { makeMonitorTask, makeProject, makeTask } from '../../../../.storybook/support/fixtures';
import { movingIds } from '../../../features/backlog/epicSelection';
import type { LaneSelection } from '../../../features/backlog/useSelection';
import { MonitorPickList } from './MonitorPickList';

const project = makeProject();
const HOTL = { id: 'HOTL', name: 'Human on the loop', color: '#0d9488' };
const items = [
  card(21, 'Draft the review queue', HOTL),
  card(22, 'Show who is waiting', HOTL),
  card(41, 'Tidy the release notes'),
];

function Phone({ initial }: { initial: number[] }) {
  const [picked, setPicked] = useState(initial);
  const picker: LaneSelection = {
    selecting: true,
    picked,
    enter: () => undefined,
    leave: () => undefined,
    toggle: (id) =>
      setPicked((now) => (now.includes(id) ? now.filter((i) => i !== id) : [...now, id])),
    set: setPicked,
  };
  const moving = movingIds(
    items.map((item) => item.task),
    picked,
  );
  return (
    <div style={{ width: 358, padding: 8 }}>
      <MonitorPickList items={items} lane="backlog" picker={picker} moving={moving} />
    </div>
  );
}

const meta = {
  title: 'Pages/Monitor/MonitorPickList',
  component: MonitorPickList,
  parameters: { layout: 'centered' },
  args: {
    items,
    lane: 'backlog',
    picker: {
      selecting: true,
      picked: [],
      enter: () => undefined,
      leave: () => undefined,
      toggle: () => undefined,
      set: () => undefined,
    },
    moving: [],
  },
  render: () => <Phone initial={[]} />,
} satisfies Meta<typeof MonitorPickList>;
export default meta;
type Story = StoryObj<typeof meta>;

/** The phone's selection of the Backlog: epics are merged cells, and a card without an epic stands alone. */
export const Grouped: Story = {
  play: async ({ canvasElement }) => {
    const page = within(canvasElement);
    await expect(page.getByRole('checkbox', { name: 'Select all cards of HOTL' })).toBeVisible();
    await expect(
      page.getByRole('checkbox', { name: 'Select all cards without an epic' }),
    ).toBeVisible();
  },
};

/** A tap on a card of an epic picks the whole epic, and the summary names it. */
export const TapPicksEpic: Story = {
  play: async ({ canvasElement }) => {
    const page = within(canvasElement);
    await expect(page.queryByRole('checkbox', { name: 'Select #21' })).toBeNull();
    await userEvent.click(page.getByRole('checkbox', { name: 'Select all cards of HOTL' }));
    await expect(await page.findByText('2 cards will move (epic HOTL)')).toBeVisible();
  },
};

/** A card without an epic keeps its own check and goes alone. */
export const LooseCard: Story = {
  render: () => <Phone initial={[]} />,
  play: async ({ canvasElement }) => {
    const page = within(canvasElement);
    await userEvent.click(page.getByRole('checkbox', { name: 'Select #41' }));
    await expect(await page.findByText('1 card will move')).toBeVisible();
  },
};

/** A Backlog card of the sample. Its `title` key sits here, after the meta, because the coverage check reads the first `title:` of the file. */
function card(id: number, title: string, epic: typeof HOTL | null = null) {
  return makeMonitorTask(makeTask({ id, title, taskStatus: 'backlog', epic }), project);
}
