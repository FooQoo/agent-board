import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, userEvent, waitFor, within } from 'storybook/test';
import { AGED_DONE, BOARD, NOW, OTHER_WAITING, PROJECT, WORKING } from '../fixtures';
import { LampBoard } from './LampBoard';

// The Lamp board with fixed sessions: no server is involved.
const meta = {
  title: 'Lamp/LampBoard',
  component: LampBoard,
  args: { sessions: BOARD.sessions, now: NOW, variant: 'desktop', loaded: true },
  decorators: [
    (Story) => (
      <div style={{ height: '100vh' }}>
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof LampBoard>;
export default meta;
type Story = StoryObj<typeof meta>;

/** Desktop: the waiting chat leads, finished ones follow, working ones share the bottom rows. */
export const Desktop: Story = {
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const lead = canvas.getByText('Fix the checkout page').closest('.lamp-card') as HTMLElement;
    await expect(lead).toHaveAttribute('data-state', 'waiting');
    const working = canvas.getByText('Port the status board').closest('.lamp-card') as HTMLElement;
    // The hero row is the tallest.
    await expect(lead.getBoundingClientRect().height).toBeGreaterThan(
      working.getBoundingClientRect().height,
    );
    await expect(canvas.getByText(/3 subagents running/)).toBeVisible();
  },
};

/** Phone width: the same cards, stacked to fill the narrow screen. */
export const Phone: Story = {
  args: { variant: 'phone' },
  globals: { width: 'phone-375' },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByText('Fix the checkout page')).toBeVisible();
  },
};

/** The chats of the project on screen come first; another project's waiting chat follows. */
export const OtherProjects: Story = {
  args: { sessions: [OTHER_WAITING, ...BOARD.sessions], project: PROJECT },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    const here = canvas.getByText('Fix the checkout page').getBoundingClientRect();
    const other = canvas.getByText('Draft the blog post').getBoundingClientRect();
    await expect(other.top).toBeGreaterThan(here.top);
  },
};

/** The × hides a card on this device until its chat changes; the button below brings them back. */
export const HideCard: Story = {
  beforeEach: () => {
    window.localStorage.removeItem('agboard.lamp.hidden');
  },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.click(
      canvas.getByRole('button', { name: 'Hide until something changes: Fix the checkout page' }),
    );
    await waitFor(() => expect(canvas.queryByText('Fix the checkout page')).toBeNull());
    await userEvent.click(canvas.getByRole('button', { name: 'Show 1 hidden' }));
    await expect(canvas.getByText('Fix the checkout page')).toBeVisible();
    window.localStorage.removeItem('agboard.lamp.hidden');
  },
};

/** Old stopped chats are dimmed, never hidden. */
export const Aged: Story = {
  args: { sessions: [AGED_DONE, WORKING] },
  play: async ({ canvasElement }) => {
    const card = within(canvasElement)
      .getByText('Rename the settings keys')
      .closest('.lamp-card') as HTMLElement;
    await expect(card.classList.contains('lamp-card--aged')).toBe(true);
  },
};

/** No chat yet. */
export const Empty: Story = {
  args: { sessions: [] },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByText('No sessions')).toBeVisible();
  },
};

/** Desktop in Japanese and the dark theme. */
export const DesktopJapaneseDark: Story = {
  globals: { locale: 'ja', mode: 'dark' },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByText('Bash の許可待ち')).toBeVisible();
  },
};

/** Phone in Japanese and the dark theme. */
export const PhoneJapaneseDark: Story = {
  args: { variant: 'phone' },
  globals: { locale: 'ja', mode: 'dark', width: 'phone-375' },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getAllByText('待っています').length).toBeGreaterThan(0);
  },
};
