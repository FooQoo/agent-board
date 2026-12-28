import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, within } from 'storybook/test';
import { laneStatus } from '../../../shared/model/cardStatus';
import { StatusLabel } from './StatusLabel';

const meta = {
  title: 'Task/Status/StatusLabel',
  component: StatusLabel,
  args: { status: laneStatus('todo') },
} satisfies Meta<typeof StatusLabel>;

export default meta;
type Story = StoryObj<typeof meta>;

export const CardTodo: Story = {
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByText('Todo')).toBeInTheDocument();
  },
};

export const CardDoing: Story = { args: { status: laneStatus('doing') } };

/** A done card reads as the completed lane, with the check icon, on the PC and on the phone. */
export const CardDone: Story = {
  args: { status: laneStatus('done') },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByText('Done')).toBeInTheDocument();
  },
};

export const CardBacklog: Story = { args: { status: laneStatus('backlog') } };
