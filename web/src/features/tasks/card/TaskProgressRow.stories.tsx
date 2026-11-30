import type { Meta, StoryObj } from '@storybook/react-vite';
import { fn } from 'storybook/test';
import { makeTask } from '../../../../.storybook/support/fixtures';
import { TaskProgressRow } from './TaskProgressRow';

const meta = {
  title: 'Task/Card/TaskProgressRow',
  component: TaskProgressRow,
  args: {
    task: makeTask({ id: 41, title: 'Prepare release', taskStatus: 'doing' }),
    grip: (
      <button type="button" aria-label="Reorder task">
        ↕
      </button>
    ),
    disabled: false,
    onOpen: fn(),
  },
} satisfies Meta<typeof TaskProgressRow>;

export default meta;
type Story = StoryObj<typeof meta>;

export const Default: Story = {};

/** A row of a card that waits for an earlier card of the epic: the badge, in the row greyed out as the table does. */
export const Waiting: Story = {
  args: {
    task: makeTask({ id: 42, title: 'Publish the notes', taskStatus: 'todo', waitingFor: 41 }),
  },
  decorators: [
    (Story) => (
      <ul style={{ listStyle: 'none', margin: 0, padding: 0, maxWidth: 320 }}>
        <li className="epic-progress__row card card--waiting">
          <Story />
        </li>
      </ul>
    ),
  ],
};
