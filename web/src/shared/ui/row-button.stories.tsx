import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, userEvent, within } from 'storybook/test';
import { LinkButton, RowButton } from './row-button';

const meta = {
  title: 'Shared/UI/RowButton',
  component: RowButton,
} satisfies Meta<typeof RowButton>;

export default meta;
type Story = StoryObj<typeof meta>;

/** A row that is a button: the caller's class draws the box, the part gives the type and the focus ring. */
export const Row: Story = {
  args: { onClick: fn(), children: 'Open the task' },
  play: async ({ canvasElement, args }) => {
    const button = within(canvasElement).getByRole('button', { name: 'Open the task' });
    await expect(button).toHaveAttribute('type', 'button');
    await userEvent.click(button);
    await expect(args.onClick).toHaveBeenCalledTimes(1);
  },
};

export const Disabled: Story = {
  args: { disabled: true, children: 'Not available' },
};

/** Keyboard focus draws the app's one focus ring. */
export const Focused: Story = {
  args: { children: 'Focused row' },
  play: async ({ canvasElement }) => {
    await userEvent.tab();
    const button = within(canvasElement).getByRole('button', { name: 'Focused row' });
    await expect(button).toHaveFocus();
    await expect(getComputedStyle(button).outlineWidth).toBe('2px');
  },
};

/** The inline link form, in the middle of a line of text. */
export const Link: Story = {
  render: () => (
    <p style={{ fontSize: 13 }}>
      Nothing typed yet. <LinkButton onClick={() => undefined}>Clear</LinkButton>
    </p>
  ),
  play: async ({ canvasElement }) => {
    const link = within(canvasElement).getByRole('button', { name: 'Clear' });
    await expect(getComputedStyle(link).textDecorationLine).toBe('underline');
  },
};
