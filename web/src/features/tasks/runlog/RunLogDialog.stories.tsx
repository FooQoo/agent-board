import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, userEvent, within } from 'storybook/test';
import { modalDocsParameters } from '../../../../.storybook/support/modal-docs';
import { RunLogDialog } from './RunLogDialog';
import { ENDED_LOG, FAILED_LOG, LIVE_LOG, LOADING_LOG } from './runLogSamples';

const meta = {
  title: 'Task/RunLog/RunLogDialog',
  component: RunLogDialog,
  parameters: { layout: 'fullscreen', ...modalDocsParameters },
  args: {
    title: 'Retire old endpoint',
    log: LIVE_LOG,
    status: 'open',
    onClose: fn(),
  },
} satisfies Meta<typeof RunLogDialog>;
export default meta;
type Story = StoryObj<typeof meta>;

const PHONE = {
  args: { kind: 'sheet' as const },
  parameters: { storyFrame: 'monitor' as const },
  globals: { width: 'phone-375' },
};

export const Live: Story = {};
export const Ended: Story = { args: { log: ENDED_LOG, status: 'ended' } };
export const Failed: Story = { args: { log: FAILED_LOG, status: 'ended' } };
export const Loading: Story = { args: { log: LOADING_LOG, status: 'connecting' } };

export const Stoppable: Story = {
  args: { onStop: fn(async () => null) },
  play: async ({ args }) => {
    const page = within(document.body);
    await userEvent.click(await page.findByRole('button', { name: 'Stop the run' }));
    await expect(args.onStop).toHaveBeenCalledTimes(1);
  },
};
export const StopRefused: Story = {
  args: { onStop: fn(async () => 'The run is still starting; stop it again in a moment.') },
  play: async () => {
    const page = within(document.body);
    await userEvent.click(await page.findByRole('button', { name: 'Stop the run' }));
    await expect(await page.findByRole('alert')).toHaveTextContent(/still starting/);
    await expect(page.getByRole('button', { name: 'Stop the run' })).toBeEnabled();
  },
};
export const StopHiddenWhenEnded: Story = {
  args: { log: ENDED_LOG, status: 'ended', onStop: fn(async () => null) },
  play: async () => {
    await expect(within(document.body).queryByRole('button', { name: 'Stop the run' })).toBeNull();
  },
};

export const PhoneLive: Story = PHONE;
export const PhoneStoppable: Story = {
  ...PHONE,
  args: { ...PHONE.args, onStop: fn(async () => null) },
};
export const PhoneEnded: Story = {
  ...PHONE,
  args: { ...PHONE.args, log: ENDED_LOG, status: 'ended' },
};

export const JapaneseDark: Story = {
  globals: { locale: 'ja', mode: 'dark' },
};
export const PhoneJapaneseDark: Story = {
  ...PHONE,
  globals: { width: 'phone-375', locale: 'ja', mode: 'dark' },
};
