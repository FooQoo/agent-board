import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, userEvent, within } from 'storybook/test';
import { EpicSeriesControl } from './EpicSeriesControl';
import { NO_SERIES } from './seriesApi';

const meta = {
  title: 'Epic/Series/EpicSeriesControl',
  component: EpicSeriesControl,
  args: { series: NO_SERIES, busy: false, error: null, onStart: fn(), onStop: fn() },
} satisfies Meta<typeof EpicSeriesControl>;

export default meta;
type Story = StoryObj<typeof meta>;

const stopped = (kind: string, taskId: number | null) => ({
  ...NO_SERIES,
  state: 'stopped' as const,
  stop: { kind, taskId, message: kind },
});

/** A series never started: one button, pressed once to run the epic, with no confirmation. */
export const Idle: Story = {
  play: async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    await userEvent.click(canvas.getByRole('button', { name: 'Run in order' }));
    await expect(args.onStart).toHaveBeenCalledTimes(1);
    await expect(canvas.queryByRole('status')).not.toBeInTheDocument();
  },
};

/** While it runs, the same button stops the whole series and the line names the running card. */
export const Running: Story = {
  args: { series: { ...NO_SERIES, state: 'running', activeTaskIds: [12], startedTaskIds: [12] } },
  play: async ({ canvasElement, args }) => {
    const canvas = within(canvasElement);
    await expect(canvas.getByRole('status')).toHaveTextContent('Running card #12');
    await userEvent.click(canvas.getByRole('button', { name: 'Stop the series' }));
    await expect(args.onStop).toHaveBeenCalledTimes(1);
  },
};

/** Between two cards the line names the card that starts next. */
export const NextCard: Story = {
  args: { series: { ...NO_SERIES, state: 'running', nextTaskId: 14 } },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByRole('status')).toHaveTextContent('Next: card #14');
  },
};

/** A card waits for an answer: the series stopped, and pressing again continues from there. */
export const StoppedForQuestion: Story = {
  args: { series: stopped('question', 12) },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(canvas.getByRole('status')).toHaveTextContent('card #12 waits for an answer');
    await expect(canvas.getByRole('button', { name: 'Continue in order' })).toBeEnabled();
  },
};

/** A failed run stops the series and says which card failed. */
export const StoppedForFailure: Story = {
  args: { series: stopped('failed', 13) },
  play: async ({ canvasElement }) => {
    const note = within(canvasElement).getByRole('status');
    await expect(note).toHaveTextContent('the run of card #13 failed');
    await expect(note).toHaveAttribute('data-stop-kind', 'failed');
  },
};

/** A card without an agent that has a tool stops the series. */
export const StoppedForMissingTool: Story = {
  args: { series: stopped('no_tool', 15) },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByRole('status')).toHaveTextContent(
      'card #15 has no agent with a tool',
    );
  },
};

/** After the last card the series ends; pressing again begins a new pass. */
export const NothingLeft: Story = {
  args: { series: stopped('nothing_left', null) },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(canvas.getByRole('status')).toHaveTextContent('no runnable card remains');
    await expect(canvas.getByRole('button', { name: 'Run in order' })).toBeVisible();
  },
};

/** A person's stop of the whole series. */
export const StoppedByPerson: Story = {
  args: { series: stopped('person', null) },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByRole('status')).toHaveTextContent('Stopped by you');
  },
};

/** A start the server refused shows its reason and leaves the button usable. */
export const StartFailed: Story = {
  args: { error: 'The epic was not found.' },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByRole('status')).toHaveTextContent(
      'The epic was not found.',
    );
  },
};

/** The button is disabled while a press is being sent. */
export const Busy: Story = {
  args: { busy: true },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByRole('button')).toBeDisabled();
  },
};

/** The Japanese labels and reasons. */
export const Japanese: Story = {
  globals: { locale: 'ja' },
  args: { series: stopped('question', 12) },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(canvas.getByRole('button', { name: '続きを順に実行' })).toBeVisible();
    await expect(canvas.getByRole('status')).toHaveTextContent('カード #12 が回答を待っています');
  },
};

/** A narrow column keeps the button and the line readable. */
export const Narrow: Story = {
  args: { series: stopped('failed', 13) },
  decorators: [
    (Story) => (
      <div style={{ width: 240 }}>
        <Story />
      </div>
    ),
  ],
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByRole('status')).toBeVisible();
  },
};
