import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, userEvent, within } from 'storybook/test';
import { modalDocsParameters } from '../../../../.storybook/support/modal-docs';
import { RunLogDialog } from './RunLogDialog';
import {
  CHAT_EVENTS,
  CHAT_LOCALS,
  CHAT_NOTES,
  ENDED_LOG,
  FAILED_LOG,
  LIVE_LOG,
  LOADING_LOG,
  WORKING_LOG,
} from './runLogSamples';

const meta = {
  title: 'Task/RunLog/RunLogDialog',
  component: RunLogDialog,
  parameters: { layout: 'fullscreen', ...modalDocsParameters },
  args: {
    projectId: '0f1e2d3c4b5a69788796a5b4c3d2e1f0',
    taskId: 7,
    title: 'Retire old endpoint',
    log: LIVE_LOG,
    status: 'open',
    onClose: fn(),
    onSendNote: fn(async () => {}),
  },
  beforeEach: () => {
    sessionStorage.clear();
  },
} satisfies Meta<typeof RunLogDialog>;
export default meta;
type Story = StoryObj<typeof meta>;

const PHONE = {
  args: { kind: 'sheet' as const },
  parameters: { storyFrame: 'monitor' as const },
  globals: { width: 'phone-375' },
};

const field = () => within(document.body).findByRole('textbox', { name: 'Note to the run' });

export const Live: Story = {};
export const Ended: Story = { args: { log: ENDED_LOG, status: 'ended' } };
export const Failed: Story = { args: { log: FAILED_LOG, status: 'ended' } };
export const Loading: Story = { args: { log: LOADING_LOG, status: 'connecting' } };

/** While the agent works and the field is empty, the round button is Stop; with text it is Send. */
export const Stoppable: Story = {
  args: { log: WORKING_LOG, onStop: fn(async () => null) },
  play: async ({ args }) => {
    const page = within(document.body);
    await userEvent.click(await page.findByRole('button', { name: 'Stop the run' }));
    await expect(args.onStop).toHaveBeenCalledTimes(1);
  },
};
export const StopBecomesSend: Story = {
  args: { log: WORKING_LOG, onStop: fn(async () => null) },
  play: async () => {
    const page = within(document.body);
    await expect(await page.findByRole('button', { name: 'Stop the run' })).toBeEnabled();
    await userEvent.type(await field(), 'One more thing');
    await expect(page.queryByRole('button', { name: 'Stop the run' })).toBeNull();
    await expect(page.getByRole('button', { name: 'Send' })).toBeEnabled();
  },
};
export const StopRefused: Story = {
  args: {
    log: WORKING_LOG,
    onStop: fn(async () => 'The run is still starting; stop it again in a moment.'),
  },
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

/** Enter sends, Shift+Enter adds a line. */
export const SendWithEnter: Story = {
  play: async ({ args }) => {
    const box = await field();
    await userEvent.type(box, 'Use the new API.{Shift>}{Enter}{/Shift}Thanks.');
    await expect(args.onSendNote).not.toHaveBeenCalled();
    await userEvent.keyboard('{Enter}');
    await expect(args.onSendNote).toHaveBeenCalledWith('Use the new API.\nThanks.', []);
    await expect(box).toHaveValue('');
  },
};
export const SendWithButton: Story = {
  play: async ({ args }) => {
    await userEvent.type(await field(), 'Hello');
    await userEvent.click(within(document.body).getByRole('button', { name: 'Send' }));
    await expect(args.onSendNote).toHaveBeenCalledWith('Hello', []);
  },
};
export const NoteFieldOffWhenEnded: Story = {
  args: { log: ENDED_LOG, status: 'ended' },
  play: async () => {
    const page = within(document.body);
    await expect(await field()).toBeDisabled();
    await expect(await page.findByText(/not live and has no saved session/)).toBeInTheDocument();
  },
};
/** A stopped or ended card with a saved session: sending resumes it. */
export const SendAndResume: Story = {
  args: { log: ENDED_LOG, status: 'ended', idleSend: 'resume' },
  play: async ({ args }) => {
    const page = within(document.body);
    await expect(await page.findByText(/Sending resumes its saved session/)).toBeInTheDocument();
    await userEvent.type(await field(), 'Continue with the tests');
    await userEvent.click(page.getByRole('button', { name: 'Send and resume' }));
    await expect(args.onSendNote).toHaveBeenCalledWith('Continue with the tests', []);
  },
};
/** A run that is going but takes no live messages: the note waits for the agent's next step. */
export const QueuedForTheNextStep: Story = {
  args: { log: { ...LIVE_LOG, live: false }, idleSend: 'queue' },
  play: async () => {
    await expect(await within(document.body).findByText(/at its next step/)).toBeInTheDocument();
  },
};
/** Notes in every stage of delivery, in the dialog. */
export const ChatWithDelivery: Story = {
  args: {
    log: { ...LIVE_LOG, events: CHAT_EVENTS, nextSeq: CHAT_EVENTS.length },
    notes: CHAT_NOTES,
    locals: CHAT_LOCALS,
    onStop: fn(async () => null),
  },
};

/** Pictures are picked, shown as thumbnails, removable, and sent with the text. */
export const AttachImages: Story = {
  play: async ({ args }) => {
    const page = within(document.body);
    const png = new File(['x'], 'shot.png', { type: 'image/png' });
    await userEvent.upload(await page.findByTestId('composer-picker'), png);
    await expect(
      await page.findByRole('list', { name: /image|picture|attach/i }),
    ).toBeInTheDocument();
    await expect(page.getByText('Write a message to send with the images.')).toBeInTheDocument();
    await userEvent.type(await field(), 'This is the screen');
    await userEvent.click(page.getByRole('button', { name: 'Send' }));
    await expect(args.onSendNote).toHaveBeenCalledWith(
      'This is the screen',
      expect.arrayContaining([expect.objectContaining({ name: 'shot.png' })]),
    );
  },
};

export const PhoneLive: Story = PHONE;

/** The keyboard is up (the root marker): the pictures to send fold to one small line. */
export const PhoneKeyboardOpen: Story = {
  ...PHONE,
  beforeEach: () => {
    sessionStorage.clear();
    document.documentElement.setAttribute('data-visual-keyboard', '');
    return () => document.documentElement.removeAttribute('data-visual-keyboard');
  },
  play: async () => {
    const page = within(document.body);
    const png = new File(['x'], 'shot.png', { type: 'image/png' });
    await userEvent.upload(await page.findByTestId('composer-picker'), png);
    const thumb = (await page.findByRole('list', { name: /attach/i })).querySelector('li');
    await expect((thumb as HTMLElement).offsetHeight).toBe(32);
  },
};
export const PhoneStoppable: Story = {
  ...PHONE,
  args: { ...PHONE.args, log: WORKING_LOG, onStop: fn(async () => null) },
};
export const PhoneSendAndResumeJapaneseDark: Story = {
  ...PHONE,
  args: { ...PHONE.args, log: ENDED_LOG, status: 'ended', idleSend: 'resume' },
  globals: { width: 'phone-375', locale: 'ja', mode: 'dark' },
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
