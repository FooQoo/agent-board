import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, userEvent, within } from 'storybook/test';
import { WorktreeRemoveConfirm } from './WorktreeRemoveConfirm';

const meta = {
  title: 'Task/Worktree/WorktreeRemoveConfirm',
  component: WorktreeRemoveConfirm,
  args: {
    kind: 'dialog',
    task: { id: 12, title: 'Draft the release notes' },
    branch: 'rap/t12-draft-the-release-notes',
    inspection: { changes: [], unpublishedCommits: [] },
    busy: false,
    error: null,
    onConfirm: fn(),
    onCancel: fn(),
  },
} satisfies Meta<typeof WorktreeRemoveConfirm>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Nothing would be lost: Keep and Remove are equal buttons. */
export const Clean: Story = {
  play: async ({ args }) => {
    const dialog = within(document.body).getByRole('dialog', { name: 'Remove this worktree?' });
    await expect(dialog).toHaveTextContent('Nothing is lost');
    const keep = within(dialog).getByRole('button', { name: 'Keep it' });
    const remove = within(dialog).getByRole('button', { name: 'Remove it' });
    await expect(Math.abs(keep.offsetWidth - remove.offsetWidth)).toBeLessThan(2);
    await userEvent.click(remove);
    await expect(args.onConfirm).toHaveBeenCalledOnce();
    await userEvent.click(keep);
    await expect(args.onCancel).toHaveBeenCalledOnce();
  },
};

/** What would be lost is listed first: the changes, and the commits that stay on the branch. */
export const WithUnsavedWork: Story = {
  args: {
    inspection: {
      changes: ['M  src/main.rs', '?? notes.txt'],
      unpublishedCommits: ['a1b2c3d Add the draft'],
    },
  },
  play: async () => {
    const dialog = within(document.body).getByRole('dialog');
    await expect(dialog).toHaveTextContent('Uncommitted changes that will be lost');
    await expect(within(dialog).getByText('?? notes.txt')).toBeInTheDocument();
    await expect(dialog).toHaveTextContent('they stay on branch rap/t12-draft-the-release-notes');
    await expect(within(dialog).getByText('a1b2c3d Add the draft')).toBeInTheDocument();
    await expect(dialog).not.toHaveTextContent('Nothing is lost');
  },
};

/** A long list is cut and counted. */
export const LongList: Story = {
  args: {
    inspection: {
      changes: Array.from({ length: 14 }, (_, index) => `?? file-${index}.txt`),
      unpublishedCommits: [],
    },
  },
  play: async () => {
    const dialog = within(document.body).getByRole('dialog');
    await expect(within(dialog).getByText('…and 4 more')).toBeInTheDocument();
  },
};

/** On a phone the same question is a bottom sheet. */
export const Sheet: Story = {
  args: { kind: 'sheet' },
  play: async () => {
    const sheet = await within(document.body).findByRole('dialog', {
      name: 'Remove this worktree?',
    });
    await expect(within(sheet).getByRole('button', { name: 'Remove it' })).toBeEnabled();
  },
};

/** While the removal is sent both buttons wait. */
export const Removing: Story = {
  args: { busy: true },
  play: async () => {
    const dialog = within(document.body).getByRole('dialog');
    await expect(within(dialog).getByRole('button', { name: 'Keep it' })).toBeDisabled();
    await expect(within(dialog).getByRole('button', { name: 'Removing…' })).toBeDisabled();
  },
};

/** A refused removal shows the server's reason. */
export const Refused: Story = {
  args: { error: 'the worktree was kept: it has uncommitted changes' },
  play: async () => {
    await expect(within(document.body).getByRole('alert')).toHaveTextContent('uncommitted');
  },
};
