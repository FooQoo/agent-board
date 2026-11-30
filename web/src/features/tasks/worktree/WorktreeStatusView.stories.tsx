import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, userEvent, within } from 'storybook/test';
import { WorktreeStatusView } from './WorktreeStatusView';
import type { WorktreeRow } from './worktreeApi';

const ROW: WorktreeRow = {
  projectId: 'p1',
  taskId: 12,
  path: '/data/worktrees/p1/t12',
  branch: 'rap/t12-draft-the-release-notes',
  baseRef: 'origin/main',
  mode: 'worktree',
  state: 'ready',
  reason: '',
  retainedUntil: null,
};

const meta = {
  title: 'Task/Worktree/WorktreeStatusView',
  component: WorktreeStatusView,
  args: { row: ROW, waitingForSlot: false, onRemove: fn() },
} satisfies Meta<typeof WorktreeStatusView>;
export default meta;
type Story = StoryObj<typeof meta>;

const PHONE = {
  args: { compact: true },
  globals: { width: 'phone-375' },
};

/** A card with its own worktree: the branch, the state, the parallel note, and the remove button. */
export const OwnReady: Story = {
  play: async ({ canvasElement, args }) => {
    const view = within(canvasElement);
    await expect(view.getByText('rap/t12-draft-the-release-notes')).toBeVisible();
    await expect(view.getByText('Ready')).toBeVisible();
    await expect(view.getByText(/runs in parallel with other cards/)).toBeVisible();
    await userEvent.click(view.getByRole('button', { name: 'Remove worktree' }));
    await expect(args.onRemove).toHaveBeenCalledOnce();
  },
};

/** A run holds the worktree, so it cannot be removed. */
export const InUse: Story = {
  args: { row: { ...ROW, state: 'in_use' } },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await expect(view.getByText('In use by a run')).toBeVisible();
    await expect(view.queryByRole('button', { name: 'Remove worktree' })).toBeNull();
  },
};

/** The worktree is made and its setup command runs. */
export const Preparing: Story = {
  args: { row: { ...ROW, state: 'creating' } },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await expect(view.getByText('Preparing…')).toBeVisible();
    await expect(view.queryByRole('button', { name: 'Remove worktree' })).toBeNull();
  },
};

/** A finished card's worktree stays for a while, with the reason and the day it goes. */
export const Retained: Story = {
  args: {
    row: {
      ...ROW,
      state: 'retained',
      reason: 'The card is done; the worktree is removed after 7 days.',
      retainedUntil: 1_800_000_000,
    },
  },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await expect(view.getByText('Retained')).toBeVisible();
    await expect(view.getByText(/removed after 7 days/)).toBeVisible();
    await expect(view.getByText(/^Removed after /)).toBeVisible();
  },
};

/** Kept because it holds unsaved work: the reason, and no day it goes. */
export const KeptWithUnsavedWork: Story = {
  args: {
    row: { ...ROW, state: 'retained', reason: 'Kept: it has uncommitted changes.' },
  },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await expect(view.getByText('Kept: it has uncommitted changes.')).toBeVisible();
    await expect(view.queryByText(/^Removed after /)).toBeNull();
  },
};

/** The worktree could not be made or set up; the reason tells why. */
export const Failed: Story = {
  args: {
    row: {
      ...ROW,
      state: 'failed',
      reason: 'The folder is missing; it is made again when the card runs.',
    },
  },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await expect(view.getByText('Failed')).toBeVisible();
    await expect(view.getByText(/made again when the card runs/)).toBeVisible();
  },
};

/** A folder that cannot have worktrees: the card shares it, one run at a time, and says why. */
export const Shared: Story = {
  args: {
    row: {
      ...ROW,
      mode: 'shared',
      branch: '',
      reason: 'the folder is not a git repository',
    },
  },
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await expect(view.getByText(/Shares the project folder/)).toBeVisible();
    await expect(view.getByText('Why: the folder is not a git repository')).toBeVisible();
    await expect(view.queryByRole('button')).toBeNull();
  },
};

/** The run is queued: it waits for a session slot. */
export const WaitingForSlot: Story = {
  args: { row: null, waitingForSlot: true },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByRole('status')).toHaveTextContent(
      'Waiting for a session slot.',
    );
  },
};

/** A card that never ran from the board says nothing. */
export const Hidden: Story = {
  args: { row: null },
  play: async ({ canvasElement }) => {
    await expect(canvasElement.querySelector('.worktree')).toBeNull();
  },
};

/** On a phone the line wraps and the remove button stays reachable. */
export const Phone: Story = {
  ...PHONE,
  play: async ({ canvasElement }) => {
    const view = within(canvasElement);
    await expect(view.getByRole('button', { name: 'Remove worktree' })).toBeVisible();
    await expect(canvasElement.scrollWidth).toBeLessThanOrEqual(canvasElement.clientWidth + 1);
  },
};
