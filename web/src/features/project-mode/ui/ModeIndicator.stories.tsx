import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, within } from 'storybook/test';
import { SPARRING } from '../model';
import { ModeIndicatorView } from './ModeIndicator';

// The chip the header shows while a project is asleep.
const meta = {
  title: 'ProjectMode/ModeIndicator',
  component: ModeIndicatorView,
  args: { mode: { ...SPARRING, mode: 'sleep', since: '2026-11-24T01:00:00Z' } },
} satisfies Meta<typeof ModeIndicatorView>;
export default meta;
type Story = StoryObj<typeof meta>;

/**
 * The chip keeps the size M button height, and its moon is 18px like the header's other icons,
 * on the chip's centre line.
 */
async function expectMoonSize(chip: HTMLElement) {
  const sizeM = Number.parseFloat(getComputedStyle(chip).getPropertyValue('--btn-m-h'));
  const box = chip.getBoundingClientRect();
  await expect(box.height).toBe(sizeM);
  const moon = (chip.querySelector('svg') as SVGElement).getBoundingClientRect();
  await expect(moon.width).toBe(18);
  await expect(moon.height).toBe(18);
  await expect(moon.top + moon.height / 2).toBeCloseTo(box.top + box.height / 2, 0);
}

/** Asleep: the chip is shown. */
export const Asleep: Story = {
  play: async ({ canvasElement }) => {
    const chip = within(canvasElement).getByRole('status');
    await expect(chip).toBeVisible();
    await expectMoonSize(chip);
  },
};

/** Asleep with held questions: the chip counts them. */
export const AsleepWithHeldQuestions: Story = {
  args: { mode: { ...SPARRING, mode: 'sleep', since: '2026-11-24T01:00:00Z', heldCount: 2 } },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByText('2 questions held')).toBeVisible();
    await expectMoonSize(within(canvasElement).getByRole('status'));
  },
};

/** Sparring is the default: the sleep mark is shown dimmed and is not a status. */
export const Sparring: Story = {
  args: { mode: SPARRING },
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await expect(canvas.queryByRole('status')).toBeNull();
    const mark = canvas.getByRole('img', { name: /Sleep mode is off/ });
    await expect(mark).toBeVisible();
    await expect(mark).toHaveAttribute('aria-disabled', 'true');
    await expectMoonSize(mark);
  },
};

/** Asleep by the schedule: the chip also says when the window ends. */
export const AsleepBySchedule: Story = {
  args: {
    mode: { ...SPARRING, mode: 'sleep', modeSource: 'schedule', until: '2026-11-24T08:00:00' },
  },
  play: async ({ canvasElement }) => {
    await expect(within(canvasElement).getByText(/^until /)).toBeInTheDocument();
  },
};
