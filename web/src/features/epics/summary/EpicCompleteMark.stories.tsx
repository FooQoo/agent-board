import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, within } from 'storybook/test';
import { EpicCompleteMark } from './EpicCompleteMark';

const meta = {
  title: 'Epic/Summary/EpicCompleteMark',
  component: EpicCompleteMark,
  args: { counts: { backlog: 0, todo: 0, doing: 0, done: 4, archived: 1, total: 5 } },
} satisfies Meta<typeof EpicCompleteMark>;
export default meta;
type Story = StoryObj<typeof meta>;
export const Complete: Story = {
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByText('Complete')).toBeInTheDocument();
  },
};
export const StillOpen: Story = {
  args: { counts: { backlog: 0, todo: 1, doing: 0, done: 4, archived: 0, total: 5 } },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).queryByText('Complete')).not.toBeInTheDocument();
  },
};
export const NoCards: Story = {
  args: { counts: { backlog: 0, todo: 0, doing: 0, done: 0, archived: 0, total: 0 } },
};
export const CountsUnavailable: Story = { args: { counts: undefined } };
