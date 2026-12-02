import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, userEvent, waitFor, within } from 'storybook/test';
import { DiscardConfirm } from './DiscardConfirm';

const meta = {
  title: 'Editor/DiscardConfirm',
  component: DiscardConfirm,
  parameters: { layout: 'fullscreen' },
  args: {
    open: true,
    onOpenChange: fn(),
    onKeep: fn(),
    onDiscard: fn(),
  },
} satisfies Meta<typeof DiscardConfirm>;

export default meta;
type Story = StoryObj<typeof meta>;

/** The two answers are equal halves of the row, and the row keeps the question's side padding. */
async function expectEvenRow() {
  const view = within(document.body);
  const dialog = await view.findByRole('dialog');
  const buttons = within(dialog)
    .getAllByRole('button')
    .filter((b) => b.closest('.dialog-actions'));
  await expect(buttons).toHaveLength(2);
  const [keepButton, discardButton] = buttons as [HTMLElement, HTMLElement];
  const row = keepButton.closest('.dialog-actions') as HTMLElement;
  const frame = row.parentElement as HTMLElement;
  await waitFor(() => {
    const keep = keepButton.getBoundingClientRect();
    const discard = discardButton.getBoundingClientRect();
    expect(Math.abs(keep.width - discard.width)).toBeLessThan(1);
    expect(Math.abs(keep.height - discard.height)).toBeLessThan(1);
    const rowBox = row.getBoundingClientRect();
    const frameBox = frame.getBoundingClientRect();
    const style = getComputedStyle(frame);
    expect(Math.abs(keep.left - rowBox.left)).toBeLessThan(1);
    expect(Math.abs(rowBox.right - discard.right)).toBeLessThan(1);
    const left = rowBox.left - frameBox.left;
    const right = frameBox.right - rowBox.right;
    expect(Math.abs(left - right)).toBeLessThan(1);
    expect(left).toBeCloseTo(
      Number.parseFloat(style.paddingLeft) + Number.parseFloat(style.borderLeftWidth),
      0,
    );
    for (const box of [keep, discard]) {
      expect(box.left).toBeGreaterThanOrEqual(frameBox.left);
      expect(box.right).toBeLessThanOrEqual(frameBox.right);
    }
  });
  return { keep: keepButton, discard: discardButton };
}

export const Dialog: Story = {
  play: async ({ args }) => {
    const { keep, discard } = await expectEvenRow();
    await expect(keep).toHaveTextContent('Keep editing');
    await expect(discard).toHaveTextContent('Discard and close');
    await userEvent.click(keep);
    await expect(args.onKeep).toHaveBeenCalledTimes(1);
    await userEvent.click(discard);
    await expect(args.onDiscard).toHaveBeenCalledTimes(1);
  },
};

export const DialogJapaneseDark: Story = {
  globals: { locale: 'ja', mode: 'dark' },
  play: async () => {
    const { keep, discard } = await expectEvenRow();
    await expect(keep).toHaveTextContent('編集に戻る');
    await expect(discard).toHaveTextContent('破棄して閉じる');
  },
};

export const DialogCustomLabels: Story = {
  args: { keepLabel: 'Back', discardLabel: 'Discard and move' },
  play: async () => {
    await expectEvenRow();
  },
};

export const PhoneSheet: Story = {
  args: { kind: 'sheet' },
  globals: { width: 'phone-375' },
  play: async () => {
    await expectEvenRow();
  },
};

export const PhoneSheetJapaneseDark: Story = {
  args: { kind: 'sheet' },
  globals: { locale: 'ja', mode: 'dark', width: 'phone-375' },
  play: async () => {
    await expectEvenRow();
  },
};
