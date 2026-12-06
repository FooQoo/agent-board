import type { Meta, StoryObj } from '@storybook/react-vite';
import { ArrowRightIcon, RotateCcwIcon, Trash2Icon } from 'lucide-react';
import { useState } from 'react';
import { expect, fn, userEvent, waitFor, within } from 'storybook/test';
import type { RevealSide } from '@/shared/lib/gesture/cardReveal';
import { SwipeRow, type SwipeRowProps } from './SwipeRow';

const onMove = fn();
const onTrash = fn();

const tiles = {
  left: [
    { id: 'todo', target: 'todo', label: 'Move to Todo', icon: <RotateCcwIcon />, onClick: onMove },
  ],
  right: [
    {
      id: 'done',
      target: 'done',
      label: 'Move to Done',
      icon: <ArrowRightIcon />,
      onClick: onMove,
    },
    { id: 'trash', label: 'Archive', icon: <Trash2Icon />, danger: true, onClick: onTrash },
  ],
};

/** The row with its reveal owned here, as a list owns which row is open. */
function Row(props: Partial<SwipeRowProps> & { initial?: RevealSide | null }) {
  const [revealed, setRevealed] = useState<RevealSide | null>(props.initial ?? null);
  return (
    <div style={{ maxWidth: 360, padding: 16 }}>
      <SwipeRow {...tiles} {...props} itemKey="1" revealed={revealed} onRevealChange={setRevealed}>
        <article
          aria-label="#1 Write the guide"
          style={{
            padding: 12,
            border: '1px solid var(--r-border)',
            borderRadius: 8,
            background: 'var(--r-surface)',
          }}
        >
          #1 Write the guide
        </article>
      </SwipeRow>
    </div>
  );
}

const meta = {
  title: 'Shared/UI/SwipeRow',
  component: SwipeRow,
  args: { revealed: null, onRevealChange: fn(), children: null },
  render: () => <Row />,
} satisfies Meta<typeof SwipeRow>;

export default meta;
type Story = StoryObj<typeof meta>;

/** A closed row: its tiles take no room and cannot be reached with the keyboard. */
export const Closed: Story = {
  play: async ({ canvasElement }) => {
    const row = canvasElement.querySelector('[data-swipe-card="1"]');
    await expect(row).not.toHaveAttribute('data-revealed');
    for (const tile of canvasElement.querySelectorAll('[data-swipe-action]'))
      await expect(tile).toHaveAttribute('tabindex', '-1');
  },
};

/** Swiped to the left: the tiles on the right are open, and a tile does its step. */
export const RevealedRight: Story = {
  render: () => <Row initial="right" />,
  play: async ({ canvasElement }) => {
    const row = canvasElement.querySelector('[data-swipe-card="1"]');
    await expect(row).toHaveAttribute('data-revealed', 'right');
    const view = within(canvasElement);
    await userEvent.click(view.getByRole('button', { name: 'Archive' }));
    await expect(onTrash).toHaveBeenCalled();
  },
};

/** A tap on an open row closes it instead of reaching the content. */
export const TapCloses: Story = {
  render: () => <Row initial="left" />,
  play: async ({ canvasElement }) => {
    const row = canvasElement.querySelector('[data-swipe-card="1"]');
    await expect(row).toHaveAttribute('data-revealed', 'left');
    const card = canvasElement.querySelector('article');
    if (!card) throw new Error('No card.');
    await userEvent.click(card);
    await waitFor(() => expect(row).not.toHaveAttribute('data-revealed'));
  },
};

/** A tile whose step is running shows a spinner and cannot be pressed again. */
export const BusyTile: Story = {
  render: () => (
    <Row
      initial="right"
      right={[
        {
          id: 'trash',
          label: 'Archive',
          icon: <Trash2Icon />,
          danger: true,
          busy: true,
          onClick: onTrash,
        },
      ]}
      left={[]}
    />
  ),
  play: async ({ canvasElement }) => {
    const tile = within(canvasElement).getByRole('button', { name: 'Archive' });
    await expect(tile).toBeDisabled();
    await expect(tile).toHaveAttribute('aria-busy', 'true');
  },
};
