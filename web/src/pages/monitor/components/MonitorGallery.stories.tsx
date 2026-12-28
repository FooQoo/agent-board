import type { Meta, StoryObj } from '@storybook/react-vite';
import { useMemo } from 'react';
import { expect, within } from 'storybook/test';
import { makeMonitorTask, makeProject, makeTask } from '../../../../.storybook/support/fixtures';
import { MonitorView } from '../View';
import type { MonitorViewProps } from '../contracts';
import { withMonitorFixtureData } from '../fixture-provider';
import { createMonitorFixture, createMonitorFixtureProps } from '../mock';
import { MonitorSectionHeader } from './MonitorSectionHeader';

type MonitorGalleryVariant =
  | 'loaded'
  | 'empty'
  | 'loading'
  | 'data-problems'
  | 'refreshing'
  | 'stale'
  | 'section-headers'
  | 'board';

/** A card of the mock's board. */
function boardCard(id: number, title: string, taskStatus: 'backlog' | 'todo' | 'doing' | 'done') {
  return makeTask({
    id,
    title,
    taskStatus,
    agentStatus: 'idle',
  });
}

/** The project id of the mock's board. */
const BOARD_PROJECT = '0123456789abcdef0123456789abcdef';

/** The mock's board: the whole board under the bottom bar. */
function BoardScreen() {
  const project = useMemo(() => makeProject({ id: BOARD_PROJECT, name: 'agent-board' }), []);
  const data = useMemo(() => createMonitorFixture(), []);
  const base = useMemo(() => createMonitorFixtureProps(data), [data]);
  const card = (id: number, title: string, status: 'backlog' | 'todo' | 'doing' | 'done') =>
    makeMonitorTask(boardCard(id, title, status), project);
  const lists = {
    backlog: [card(31, 'Plan the release notes', 'backlog')],
    todo: [
      card(14, 'Prepare the Windows build', 'todo'),
      card(15, 'Write the setup guide', 'todo'),
      card(16, 'Refine the empty board', 'todo'),
    ],
    doing: [
      card(11, 'API refactoring', 'doing'),
      card(12, 'Restore a board from JSON', 'doing'),
      card(13, 'Check the board display', 'doing'),
    ],
    done: [
      card(9, 'Return the card list as JSON', 'done'),
      card(8, 'Initialize the board', 'done'),
    ],
  };
  const props: MonitorViewProps = {
    ...base,
    ...lists,
    summary: {
      backlog: lists.backlog.length,
      todo: lists.todo.length,
      doing: lists.doing.length,
      done: lists.done.length,
    },
    projectId: BOARD_PROJECT,
  };
  return withMonitorFixtureData(data, <MonitorView {...props} />);
}

function MonitorGallery({ variant = 'loaded' }: { variant?: MonitorGalleryVariant }) {
  const data = useMemo(() => createMonitorFixture(), []);
  const fixture = useMemo(() => createMonitorFixtureProps(data), [data]);

  if (variant === 'board') {
    return <BoardScreen />;
  }

  if (variant === 'section-headers') {
    return (
      <div className="monitor-list">
        <MonitorSectionHeader section="todo" count={fixture.todo.length} />
        <MonitorSectionHeader section="doing" count={fixture.doing.length} />
        <MonitorSectionHeader section="done" count={fixture.done.length} />
      </div>
    );
  }

  let props: MonitorViewProps = fixture;
  if (variant === 'empty') {
    props = {
      ...fixture,
      summary: { backlog: 0, todo: 0, doing: 0, done: 0 },
      backlog: [],
      todo: [],
      doing: [],
      done: [],
    };
  } else if (variant === 'loading') {
    props = {
      ...fixture,
      summary: null,
      todo: [],
      doing: [],
      done: [],
      freshness: { ...fixture.freshness, state: 'loading', lastFetchedAt: null },
    };
  } else if (variant === 'data-problems') {
    props = {
      ...fixture,
      summary: null,
      freshness: {
        ...fixture.freshness,
        state: 'partial',
        snapshotProblems: [
          {
            projectId: data.projectId,
            file: 'projects/x/tasks/2/task.json',
            field: 'body',
            reason: 'bad',
          },
        ],
      },
    };
  } else if (variant === 'refreshing') {
    props = { ...fixture, refreshing: true, freshness: { ...fixture.freshness, state: 'syncing' } };
  } else if (variant === 'stale') {
    props = { ...fixture, freshness: { ...fixture.freshness, state: 'stale' } };
  }

  return withMonitorFixtureData(data, <MonitorView {...props} />);
}

const meta = {
  title: 'Pages/Monitor/Components/MonitorGallery',
  component: MonitorGallery,
  parameters: { storyFrame: 'monitor' },
} satisfies Meta<typeof MonitorGallery>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Loaded: Story = {};

const mobileJapaneseLight = {
  locale: 'ja',
  mode: 'light',
  accent: 'blue',
  width: 'phone-375',
} as const;

export const Empty: Story = {
  args: { variant: 'empty' },
  globals: mobileJapaneseLight,
};

export const Loading: Story = {
  args: { variant: 'loading' },
  globals: mobileJapaneseLight,
};

export const DataProblems: Story = {
  args: { variant: 'data-problems' },
  globals: mobileJapaneseLight,
};

/** A refresh the person asked for is running, so the button waits. */
export const Refreshing: Story = {
  args: { variant: 'refreshing' },
  globals: { locale: 'en', mode: 'dark', accent: 'blue', width: 'phone-375' },
};

/** The notifications stopped: the list is marked as not current and can be refreshed by hand. */
export const Stale: Story = {
  args: { variant: 'stale' },
  globals: { locale: 'en', mode: 'dark', accent: 'blue', width: 'phone-320' },
};

export const SectionHeaders: Story = {
  args: { variant: 'section-headers' },
  globals: mobileJapaneseLight,
};

/** The bottom bar: Board, Lamp, Archive and Settings. */
export const BottomBar: Story = {
  args: { variant: 'board' },
  globals: mobileJapaneseLight,
  play: async ({ canvasElement }) => {
    const bar = within(canvasElement).getByRole('navigation', { name: '主なナビゲーション' });
    await expect(within(bar).getAllByRole('button')).toHaveLength(4);
    await expect(within(bar).getByRole('button', { name: 'ランプ' })).toBeVisible();
    await expect(within(bar).queryByRole('button', { name: /メッセージ/ })).toBeNull();
    await expect(within(canvasElement).queryByRole('region', { name: 'メッセージ' })).toBeNull();
  },
};

/** The dock takes the selected theme color: yellow, a light accent. */
export const BottomBarYellow: Story = {
  args: { variant: 'board' },
  globals: { ...mobileJapaneseLight, accent: 'yellow' },
};

/** The dock in dark mode. */
export const BottomBarDark: Story = {
  args: { variant: 'board' },
  globals: { ...mobileJapaneseLight, mode: 'dark' },
};
