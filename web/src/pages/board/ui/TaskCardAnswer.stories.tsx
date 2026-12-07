import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, within } from 'storybook/test';
import { makeTask } from '../../../../.storybook/support/fixtures';
import { TaskCardView } from '../../../features/tasks/card/TaskCard';
import { CardAnswerSlot } from './CardAnswerSlot';

// The answer button belongs to the message screens, so the card stories that show it sit with the
// page that joins the two. They stay in the card's Storybook group.
const meta = {
  title: 'Task/Card/TaskCard',
  component: TaskCardView,
  args: {
    task: makeTask({ id: 42, title: 'Review the component split' }),
    selected: false,
    onSelect: fn(),
  },
  render: (args) => <TaskCardView {...args} />,
} satisfies Meta<typeof TaskCardView>;
export default meta;
type Story = StoryObj<typeof meta>;

/** A card with a decision request: the button replaces the question, as the board's TaskCard draws it. */
const answerCard = (): Story['args'] => ({
  task: makeTask({
    id: 11,
    title: 'API refactor',
    awaitingAnswer: true,
    pendingReason: 'How much compatibility should v2 keep?',
    pendingRequestId: 'request-11',
    pendingChoices: [
      { id: 'keep', label: 'Keep compatibility' },
      { id: 'break', label: 'Allow the breaking change' },
    ],
  }),
  showPendingReason: false,
  children: (
    <div className="card__answer">
      <CardAnswerSlot taskId={11} onAnswer={fn()} />
    </div>
  ),
});
export const PendingWithAnswer: Story = {
  args: answerCard(),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(canvas.getByRole('button', { name: 'Answer the question' })).toBeInTheDocument();
    await expect(canvas.queryByText('How much compatibility should v2 keep?')).toBeNull();
    const button = canvas.getByRole('button', { name: 'Answer the question' });
    await expect(button.getBoundingClientRect().height).toBe(38);
  },
};
export const PendingSelected: Story = {
  args: { ...answerCard(), selected: true },
  play: async ({ canvasElement }) => {
    const button = within(canvasElement).getByRole('button', { name: 'Answer the question' });
    const item = button.closest<HTMLElement>('.card__item');
    const card = item?.querySelector<HTMLElement>('.card');
    if (!item || !card) throw new Error('The card frame is missing.');
    const accent = getComputedStyle(button).backgroundColor;
    // The selected frame surrounds the answer button, not only the card above it.
    await expect(getComputedStyle(item).borderTopColor).toBe(accent);
    await expect(getComputedStyle(item).borderBottomColor).toBe(accent);
    await expect(getComputedStyle(card).boxShadow).toBe('none');
  },
};
