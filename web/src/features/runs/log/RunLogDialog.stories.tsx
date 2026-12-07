import type { Meta, StoryObj } from '@storybook/react-vite';
import { useState } from 'react';
import { expect, fn, userEvent, waitFor, within } from 'storybook/test';
import { modalDocsParameters } from '../../../../.storybook/support/modal-docs';
import type { Agent } from '../../../shared/model/agents';
import { RunLogDialog } from './RunLogDialog';
import { HISTORY_LOG, HISTORY_LOG_WITH_EARLIER, NEVER_RAN_LOG } from './runLogHistory';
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
    run: { state: 'running', savedSession: false },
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

const ENDED_RUN = { state: 'ended', savedSession: true };
const ENDED_NEW = { state: 'ended', savedSession: false };

const field = () => within(document.body).findByRole('textbox', { name: 'Note to the run' });

export const Live: Story = {};
export const Ended: Story = { args: { log: ENDED_LOG, status: 'ended', run: ENDED_RUN } };
export const Failed: Story = { args: { log: FAILED_LOG, status: 'ended', run: ENDED_RUN } };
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
/** An ended card with a saved session: the bottom is one Resume button, not the message field. */
export const ResumeWhenEnded: Story = {
  args: { log: ENDED_LOG, status: 'ended', run: ENDED_RUN, onStart: fn(async () => null) },
  play: async ({ args }) => {
    const page = within(document.body);
    await expect(page.queryByRole('textbox', { name: 'Note to the run' })).toBeNull();
    await expect(await page.findByText(/Resumes the saved session/)).toBeInTheDocument();
    await userEvent.click(await page.findByRole('button', { name: 'Resume' }));
    await expect(args.onStart).toHaveBeenCalledTimes(1);
  },
};
/** A request's plan that ended with a question left: the bar says it waits for the answer, not that it failed. */
export const PlanAwaitingAnswer: Story = {
  args: {
    log: ENDED_LOG,
    status: 'ended',
    run: { ...ENDED_RUN, answersBlocked: 'The planning agent has no tool to resume with.' },
    awaitingAnswer: true,
    onStart: fn(async () => null),
  },
  play: async () => {
    const page = within(document.body);
    await expect(await page.findByText(/waiting for your answer/)).toBeInTheDocument();
    await expect(page.getByText(/no tool to resume with/)).toBeInTheDocument();
    await expect(page.queryByText(/The run failed/)).toBeNull();
  },
};
/** The same on a phone, in Japanese and dark. */
export const PhonePlanAwaitingAnswerJapaneseDark: Story = {
  ...PHONE,
  args: { ...PHONE.args, log: ENDED_LOG, status: 'ended', run: ENDED_RUN, awaitingAnswer: true },
  globals: { width: 'phone-375', locale: 'ja', mode: 'dark' },
};
/** No saved session: the button says Run and starts a new one. */
export const RunWhenNoSavedSession: Story = {
  args: { log: ENDED_LOG, status: 'ended', run: ENDED_NEW, onStart: fn(async () => null) },
  play: async () => {
    const page = within(document.body);
    await expect(await page.findByText(/starts a new one/)).toBeInTheDocument();
    await expect(await page.findByRole('button', { name: 'Run' })).toBeEnabled();
  },
};
/** The card never ran: an empty log that says so, and Run. */
export const NeverRan: Story = {
  args: {
    log: NEVER_RAN_LOG,
    status: 'ended',
    run: { state: 'none', savedSession: false },
    onStart: fn(async () => null),
  },
  play: async () => {
    const page = within(document.body);
    await expect(await page.findByText('No run yet')).toBeInTheDocument();
    await expect(await page.findByRole('button', { name: 'Run' })).toBeEnabled();
  },
};
/** A card behind an unfinished card: Run says why and, after a confirmation, runs it out of order. */
export const RunBlockedByOrder: Story = {
  args: {
    log: NEVER_RAN_LOG,
    status: 'ended',
    run: { state: 'none', savedSession: false, orderBlockedBy: 41 },
    onStart: fn(async () => null),
    onStartOutOfOrder: fn(async () => null),
  },
  play: async ({ args }) => {
    const page = within(document.body);
    await expect(await page.findByText('Card #41 is not done yet.')).toBeInTheDocument();
    await userEvent.click(page.getByRole('button', { name: 'Run' }));
    await expect(args.onStartOutOfOrder).not.toHaveBeenCalled();
    await userEvent.click(await page.findByRole('button', { name: 'Run it now' }));
    await expect(args.onStartOutOfOrder).toHaveBeenCalledTimes(1);
    await expect(args.onStart).not.toHaveBeenCalled();
  },
};
/** The same on a phone, in Japanese. */
export const RunBlockedByOrderJapanese: Story = {
  ...PHONE,
  args: RunBlockedByOrder.args,
  globals: { ...PHONE.globals, locale: 'ja' },
  play: async () => {
    const page = within(document.body);
    await expect(await page.findByText('前のカード #41 が未完了です。')).toBeInTheDocument();
    await expect(page.getByRole('button', { name: '実行' })).toBeEnabled();
  },
};
/** A refused start keeps the button and shows the reason. */
export const StartRefused: Story = {
  args: {
    log: ENDED_LOG,
    status: 'ended',
    run: ENDED_RUN,
    onStart: fn(async () => 'The agent has no tool to run with.'),
  },
  play: async () => {
    const page = within(document.body);
    await userEvent.click(await page.findByRole('button', { name: 'Resume' }));
    await expect(await page.findByText('The agent has no tool to run with.')).toBeInTheDocument();
    await expect(page.getByRole('button', { name: 'Resume' })).toBeEnabled();
  },
};
/** A queued run: a disabled Queued button, and the stop beside it. */
export const QueuedRun: Story = {
  args: {
    log: { ...LIVE_LOG, events: [], nextSeq: 0 },
    run: { state: 'queued', savedSession: true },
    onStop: fn(async () => null),
  },
  play: async ({ args }) => {
    const page = within(document.body);
    await expect(await page.findByRole('button', { name: 'Queued' })).toBeDisabled();
    await userEvent.click(page.getByRole('button', { name: 'Stop the run' }));
    await expect(args.onStop).toHaveBeenCalledTimes(1);
  },
};

function ResumeThenCompose(args: React.ComponentProps<typeof RunLogDialog>) {
  const [live, setLive] = useState(false);
  return (
    <RunLogDialog
      {...args}
      log={live ? { ...ENDED_LOG, live: true, end: null } : ENDED_LOG}
      run={{ state: live ? 'running' : 'ended', savedSession: true }}
      onStart={async () => null}
      onStarted={() => setLive(true)}
    />
  );
}
/** Pressing Resume starts the run; once it is live the message field takes the button's place. */
export const ResumeSwitchesToTheComposer: Story = {
  render: (args) => <ResumeThenCompose {...args} />,
  play: async () => {
    const page = within(document.body);
    await userEvent.click(await page.findByRole('button', { name: 'Resume' }));
    await waitFor(async () => expect(await field()).toBeEnabled());
    await expect(page.queryByRole('button', { name: 'Resume' })).toBeNull();
  },
};
/** A run that is going but takes no live messages: the note waits for the agent's next step. */
export const QueuedForTheNextStep: Story = {
  args: { log: { ...LIVE_LOG, live: false }, run: { state: 'running', savedSession: false } },
  play: async () => {
    await expect(await within(document.body).findByText(/at its next step/)).toBeInTheDocument();
  },
};
/** The card's whole history: three runs as one conversation, with a separator between them. */
export const WholeHistory: Story = {
  args: { log: HISTORY_LOG, status: 'ended', run: ENDED_RUN, onStart: fn(async () => null) },
  play: async () => {
    const page = within(document.body);
    await expect(await page.findByText(/Run 3/)).toBeInTheDocument();
    await expect(page.getByText(/Run 2 · resumed/)).toBeInTheDocument();
  },
};
/** The newest two runs are shown; Load earlier runs asks for the one before them. */
export const LoadEarlierRuns: Story = {
  args: {
    log: HISTORY_LOG_WITH_EARLIER,
    status: 'ended',
    run: ENDED_RUN,
    onLoadEarlier: fn(async () => {}),
    onStart: fn(async () => null),
  },
  play: async ({ args }) => {
    const page = within(document.body);
    await userEvent.click(await page.findByRole('button', { name: 'Load earlier runs' }));
    await expect(args.onLoadEarlier).toHaveBeenCalledTimes(1);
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
export const PhoneResumeJapaneseDark: Story = {
  ...PHONE,
  args: { ...PHONE.args, log: ENDED_LOG, status: 'ended', run: ENDED_RUN },
  globals: { width: 'phone-375', locale: 'ja', mode: 'dark' },
};
export const PhoneEnded: Story = {
  ...PHONE,
  args: { ...PHONE.args, log: ENDED_LOG, status: 'ended', run: ENDED_RUN },
};
export const PhoneWholeHistory: Story = {
  ...PHONE,
  args: { ...PHONE.args, log: HISTORY_LOG, status: 'ended', run: ENDED_RUN },
};
export const PhoneLoadEarlierRunsJapaneseDark: Story = {
  ...PHONE,
  args: {
    ...PHONE.args,
    log: HISTORY_LOG_WITH_EARLIER,
    status: 'ended',
    run: ENDED_RUN,
    onLoadEarlier: fn(async () => {}),
  },
  globals: { width: 'phone-375', locale: 'ja', mode: 'dark' },
};
export const PhoneNeverRan: Story = {
  ...PHONE,
  args: {
    ...PHONE.args,
    log: NEVER_RAN_LOG,
    status: 'ended',
    run: { state: 'none', savedSession: false },
  },
};
export const WholeHistoryJapaneseDark: Story = {
  args: { log: HISTORY_LOG, status: 'ended', run: ENDED_RUN },
  globals: { locale: 'ja', mode: 'dark' },
};
export const PhoneQueuedRun: Story = {
  ...PHONE,
  args: {
    ...PHONE.args,
    log: { ...LIVE_LOG, events: [], nextSeq: 0 },
    run: { state: 'queued', savedSession: true },
    onStop: fn(async () => null),
  },
};

const AGENTS: Agent[] = [
  {
    id: 'A-1',
    name: 'Claude coder',
    roles: { planning: true, execution: true },
    maxSessions: 3,
    tool: 'claude-code',
    archivedAt: null,
    connection: null,
  },
  {
    id: 'A-2',
    name: 'Codex coder',
    roles: { planning: false, execution: true },
    maxSessions: 3,
    tool: 'codex',
    archivedAt: null,
    connection: null,
  },
];
const LIMITED_RUN = { ...ENDED_RUN, agentId: 'A-1', reason: 'rate_limited' };
const choosing = () => ({
  log: ENDED_LOG,
  status: 'ended' as const,
  run: LIMITED_RUN,
  agents: AGENTS,
  onStart: fn(async (_agentId?: string) => null),
});

/** A stopped run: the reason, the agent choice on the current agent, and Resume. */
export const ResumeWithTheCurrentAgent: Story = {
  args: choosing(),
  play: async ({ args }) => {
    const page = within(document.body);
    await expect(await page.findByText('The agent reached its usage limit.')).toBeInTheDocument();
    await expect(await page.findByRole('button', { name: /^Agent: / })).toHaveTextContent(
      'Claude coder',
    );
    await userEvent.click(page.getByRole('button', { name: 'Resume' }));
    await expect(args.onStart).toHaveBeenCalledWith(undefined);
  },
};

/** Another agent turns the button into "Change agent and resume" and says what it does. */
export const ChangeAgentAndResume: Story = {
  args: choosing(),
  play: async ({ args }) => {
    const page = within(document.body);
    await userEvent.click(await page.findByRole('button', { name: /^Agent: / }));
    await userEvent.click(await page.findByRole('radio', { name: /Codex coder/ }));
    await expect(await page.findByText(/cannot take over the saved session/)).toBeInTheDocument();
    await userEvent.click(page.getByRole('button', { name: 'Change agent and resume' }));
    await expect(args.onStart).toHaveBeenCalledWith('A-2');
  },
};

/** A run that waits for the end of a usage limit offers the same change. */
export const WaitingForALimit: Story = {
  args: {
    ...choosing(),
    log: { ...LIVE_LOG, events: [], nextSeq: 0 },
    run: { state: 'queued', savedSession: true, agentId: 'A-1', reason: 'rate_limited' },
  },
  play: async () => {
    const page = within(document.body);
    await expect(await page.findByRole('button', { name: /^Agent: / })).toBeInTheDocument();
    await expect(await page.findByRole('button', { name: 'Resume' })).toBeEnabled();
  },
};

export const PhoneChangeAgentJapaneseDark: Story = {
  ...PHONE,
  args: { ...PHONE.args, ...choosing() },
  globals: { width: 'phone-375', locale: 'ja', mode: 'dark' },
  play: async () => {
    const page = within(document.body);
    await userEvent.click(await page.findByRole('button', { name: /^エージェント: / }));
    await userEvent.click(await page.findByRole('radio', { name: /Codex coder/ }));
    await expect(
      await page.findByRole('button', { name: 'エージェントを変えて再開' }),
    ).toBeEnabled();
  },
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

/** A completed card's run log: the conversation is readable, with no composer or run controls. */
export const ReadOnly: Story = {
  args: {
    log: ENDED_LOG,
    status: 'ended',
    run: null,
    onSendNote: undefined,
    onStart: undefined,
    onStop: undefined,
  },
  play: async () => {
    const page = within(document.body);
    const dialog = await page.findByRole('dialog');
    await expect(await page.findByText('Ended with exit code 0')).toBeInTheDocument();
    await expect(
      await page.findByText(
        'I will look for where the run button is drawn, then change its label.',
      ),
    ).toBeInTheDocument();
    await expect(page.queryByRole('textbox', { name: 'Note to the run' })).toBeNull();
    await expect(page.queryByRole('button', { name: 'Resume' })).toBeNull();
    await expect(page.queryByRole('button', { name: 'Run' })).toBeNull();
    await expect(page.queryByRole('button', { name: 'Stop the run' })).toBeNull();
    await expect(dialog.querySelector('.surface__footer')).toBeNull();
  },
};

/** A completed card whose epic session is still running: live output follows, with no controls. */
export const ReadOnlyLive: Story = {
  args: {
    log: LIVE_LOG,
    status: 'open',
    run: null,
    onSendNote: undefined,
    onStart: undefined,
    onStop: undefined,
  },
  play: async () => {
    const page = within(document.body);
    const dialog = await page.findByRole('dialog');
    await expect(await page.findByText('Live')).toBeInTheDocument();
    await expect(page.queryByRole('textbox', { name: 'Note to the run' })).toBeNull();
    await expect(page.queryByRole('button', { name: 'Stop the run' })).toBeNull();
    await expect(dialog.querySelector('.surface__footer')).toBeNull();
  },
};

/** The same read-only log on a phone: a bottom sheet with no composer or run controls. */
export const PhoneReadOnly: Story = {
  ...PHONE,
  args: { ...PHONE.args, ...ReadOnly.args },
  play: async () => {
    const page = within(document.body);
    const sheet = await page.findByRole('dialog');
    await expect(await page.findByText('Ended with exit code 0')).toBeInTheDocument();
    await expect(
      await page.findByText(
        'I will look for where the run button is drawn, then change its label.',
      ),
    ).toBeInTheDocument();
    await expect(page.queryByRole('textbox', { name: 'Note to the run' })).toBeNull();
    await expect(page.queryByRole('button', { name: 'Resume' })).toBeNull();
    await expect(page.queryByRole('button', { name: 'Run' })).toBeNull();
    await expect(page.queryByRole('button', { name: 'Stop the run' })).toBeNull();
    await expect(sheet.querySelector('.surface__footer')).toBeNull();
  },
};

export const ReadOnlyJapanese: Story = {
  args: ReadOnly.args,
  globals: { locale: 'ja' },
};

export const PhoneReadOnlyJapaneseDark: Story = {
  ...PHONE,
  args: { ...PHONE.args, ...ReadOnly.args },
  globals: { width: 'phone-375', locale: 'ja', mode: 'dark' },
};
