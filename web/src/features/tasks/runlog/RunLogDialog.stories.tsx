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

export const WithNoteField: Story = {
  args: { onSendNote: fn(async () => null) },
  play: async ({ args }) => {
    const page = within(document.body);
    const field = await page.findByRole('textbox', { name: 'Note to the run' });
    await userEvent.type(field, 'Use the new API.{Shift>}{Enter}{/Shift}Thanks.');
    await userEvent.click(page.getByRole('button', { name: 'Send' }));
    await expect(args.onSendNote).toHaveBeenCalledWith('Use the new API.\nThanks.');
  },
};
export const NoteRefused: Story = {
  args: { onSendNote: fn(async () => 'The card is Done; it cannot take a note.') },
  play: async () => {
    const page = within(document.body);
    await userEvent.type(await page.findByRole('textbox', { name: 'Note to the run' }), 'Hello');
    await userEvent.click(page.getByRole('button', { name: 'Send' }));
    await expect(await page.findByRole('alert')).toHaveTextContent(/cannot take a note/);
    await expect(page.getByRole('textbox', { name: 'Note to the run' })).toHaveValue('Hello');
  },
};
export const NoteFieldOffWhenEnded: Story = {
  args: { log: ENDED_LOG, status: 'ended', onSendNote: fn(async () => null) },
  play: async () => {
    const page = within(document.body);
    await expect(await page.findByRole('textbox', { name: 'Note to the run' })).toBeDisabled();
    await expect(
      await page.findByText('The run is not live, so it cannot take a note.'),
    ).toBeInTheDocument();
  },
};

export const PhoneLive: Story = PHONE;
export const PhoneWithNoteField: Story = {
  ...PHONE,
  args: { ...PHONE.args, onStop: fn(async () => null), onSendNote: fn(async () => null) },
};
export const PhoneNoteFieldJapaneseDark: Story = {
  ...PHONE,
  args: { ...PHONE.args, onSendNote: fn(async () => null) },
  globals: { width: 'phone-375', locale: 'ja', mode: 'dark' },
};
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

/** The height of the card detail: a probe that takes it from the shared token measures the same. */
function probeHeight(parent: HTMLElement, variable: string) {
  const probe = document.createElement('div');
  probe.style.cssText = `position:absolute;visibility:hidden;height:var(${variable})`;
  parent.append(probe);
  const height = probe.offsetHeight;
  probe.remove();
  return height;
}

export const HeightOfTheDetailPanel: Story = {
  play: async () => {
    const dialog = await within(document.body).findByRole('dialog');
    const expected = probeHeight(document.body, '--detail-panel-height');
    await expect(expected).toBeGreaterThan(0);
    await expect(Math.abs(dialog.offsetHeight - expected)).toBeLessThan(1);
  },
};

export const PhoneHeightOfTheDetailSheet: Story = {
  ...PHONE,
  play: async () => {
    const sheet = await within(document.body).findByRole('dialog');
    const expected = probeHeight(sheet, '--detail-sheet-height');
    await expect(expected).toBeGreaterThan(0);
    await expect(Math.abs(sheet.offsetHeight - expected)).toBeLessThan(1);
  },
};
