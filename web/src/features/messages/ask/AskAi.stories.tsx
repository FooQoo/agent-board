import type { Meta, StoryObj } from '@storybook/react-vite';
import { expect, fn, userEvent, waitFor, within } from 'storybook/test';
import { modalDocsParameters } from '../../../../.storybook/support/modal-docs';
import { AskAi, AskAiSheet } from './AskAi';
import { AskAiDialog } from './AskAiDialog';
import type { PickerTask } from './pickerTasks';
import type { Agent } from '../../../shared/model/agents';

const PROJECT = 'a1b2c3d4e5f60718293a4b5c6d7e8f90';
const DRAFT =
  'ログインに失敗したときの文言が分かりにくい。原因を一言で出し、再入力しやすくしてほしい。';

const meta = {
  title: 'Messages/AskAi',
  component: AskAiDialog,
  parameters: { layout: 'fullscreen', ...modalDocsParameters },
  args: { onClose: fn(), onSubmit: fn(async () => {}) },
} satisfies Meta<typeof AskAiDialog>;
export default meta;
type Story = StoryObj<typeof meta>;

// After `meta`: the coverage check reads the first `title:` of this file as the story title.
const AOI = { id: 'A-1', name: 'Aoi' };
const REN = { id: 'A-2', name: 'Ren' };
const MIO = { id: 'A-4', name: 'Mio' };
const TASKS: PickerTask[] = [
  {
    id: 552,
    title: 'Jump from a result to its task',
    taskStatus: 'doing',
    agentStatus: 'running',
    assignedAgent: AOI,
  },
  {
    id: 651,
    title: 'Hide the project name on cards',
    taskStatus: 'doing',
    agentStatus: 'paused',
    assignedAgent: REN,
  },
  {
    id: 640,
    title: 'Shorten the notification wording',
    taskStatus: 'doing',
    agentStatus: 'paused',
    awaitingAnswer: true,
    openQuestionIds: ['Q-9'],
    assignedAgent: MIO,
  },
  {
    id: 633,
    title: 'Fix the order of search results',
    taskStatus: 'doing',
    agentStatus: 'idle',
    assignedAgent: AOI,
  },
  { id: 648, title: 'Keep the phone draft', taskStatus: 'todo', assignedAgent: REN },
  { id: 644, title: 'Review the wording of a failed login', taskStatus: 'todo' },
  { id: 660, title: 'Add more export formats', taskStatus: 'backlog', assignedAgent: MIO },
  {
    id: 559,
    title: 'Align the spacing of the settings screen',
    taskStatus: 'done',
    assignedAgent: AOI,
  },
];
const LONG_TITLE =
  'Review and fix how a card with a very long title wraps and becomes hard to read in the cross-project search result list and in its detail view';
const QUESTION = 'Should the notification say "Updated" or "New"?';
const loadQuestion = async () => QUESTION;

const page = () => within(document.body);
const PHONE = {
  args: { kind: 'sheet' as const },
  parameters: { storyFrame: 'monitor' as const },
  globals: { width: 'phone-375' },
};

/** Adds two pictures through the file input, as the "Image" button does. */
async function attachImages(): Promise<void> {
  const blob = await (await fetch('/sample-attachment.png')).blob();
  const files = [
    new File([blob], 'login.png', { type: 'image/png' }),
    new File([blob], 'screen-2.png', { type: 'image/png' }),
  ];
  const input = document.querySelector<HTMLInputElement>('input[type="file"]');
  if (!input) throw new Error('the image input is missing');
  await userEvent.upload(input, files);
  await page().findByRole('button', { name: /^(Remove login\.png|login\.pngを削除)$/ });
}

const sendButton = () => page().findByRole('button', { name: /Send request|依頼する/ });
const failing = fn(async () => {
  throw new Error('The request could not be saved.');
});

/** The chat-style composer: the title, a field that fills the height, and "Image" and "Send". */
export const Dialog: Story = {
  play: async () => {
    await expect(await page().findByRole('dialog', { name: 'Ask AI' })).toBeInTheDocument();
    // The dialog fades in; wait until it is shown.
    await waitFor(() =>
      expect(page().getByRole('textbox', { name: 'What would you like done?' })).toBeVisible(),
    );
    await expect(page().getByRole('button', { name: 'Image' })).toBeVisible();
    await expect(await sendButton()).toBeDisabled();
    await expect(page().queryByText(/epic/i)).toBeNull();
  },
};

/** A typed request enables "Send request". */
export const DialogTyped: Story = {
  args: { initialText: DRAFT },
  play: async () => {
    await expect(await sendButton()).toBeEnabled();
  },
};

/** A request and two attached images as thumbnails above the toolbar. */
export const DialogWithImages: Story = {
  args: { initialText: DRAFT },
  play: async () => {
    await page().findByRole('dialog', { name: 'Ask AI' });
    await attachImages();
    await expect(page().getAllByRole('button', { name: /^Preview / })).toHaveLength(2);
  },
};

/** An image alone enables "Send request"; the missing text is then asked for. Blank text alone keeps it disabled. */
export const DialogImageOnly: Story = {
  play: async ({ args }) => {
    await page().findByRole('dialog', { name: 'Ask AI' });
    await attachImages();
    await userEvent.click(await sendButton());
    await waitFor(() => expect(page().getByText('Enter your request.')).toBeVisible());
    await expect(args.onSubmit).not.toHaveBeenCalled();
  },
};

/** Typing the text and sending hands over the text and no images. */
export const DialogSubmit: Story = {
  play: async ({ args }) => {
    const field = await page().findByRole('textbox', { name: 'What would you like done?' });
    await userEvent.click(field);
    await userEvent.keyboard('Review the release plan');
    await userEvent.click(await sendButton());
    await waitFor(() =>
      expect(args.onSubmit).toHaveBeenCalledWith({
        text: 'Review the release plan',
        attachments: [],
      }),
    );
  },
};

/** A refused send keeps the dialog, the text and the images, and shows the reason. */
export const DialogSendFailed: Story = {
  args: { initialText: DRAFT, onSubmit: failing },
  play: async () => {
    await page().findByRole('dialog', { name: 'Ask AI' });
    await attachImages();
    await userEvent.click(await sendButton());
    await expect(await page().findByRole('alert')).toHaveTextContent(
      'The request could not be saved.',
    );
    await expect(page().getByRole('textbox')).toHaveValue(DRAFT);
    await expect(page().getByRole('button', { name: 'Remove login.png' })).toBeVisible();
  },
};

/** The composer in the dark theme with images. */
export const DialogDark: Story = {
  args: { initialText: DRAFT },
  globals: { mode: 'dark' },
  play: async () => {
    await page().findByRole('dialog', { name: 'Ask AI' });
    await attachImages();
  },
};

/** The composer in Japanese. */
export const DialogJapanese: Story = {
  args: { initialText: DRAFT },
  globals: { locale: 'ja' },
  play: async () => {
    await expect(await page().findByRole('dialog', { name: 'AI に依頼' })).toBeInTheDocument();
    await waitFor(() => expect(page().getByRole('button', { name: '画像' })).toBeVisible());
    await expect(await sendButton()).toBeEnabled();
  },
};

/** The bottom sheet for a phone: the toolbar is fixed at the bottom of the sheet. */
export const Sheet: Story = {
  ...PHONE,
  play: async () => {
    const sheet = await page().findByRole('dialog', { name: 'Ask AI' });
    await expect(await sendButton()).toBeVisible();
    await expect(page().getByRole('button', { name: 'Image' })).toBeVisible();
    await expect(page().queryByRole('button', { name: /^Cancel$/ })).toBeNull();
    const field = page().getByRole('textbox', { name: 'What would you like done?' });
    // 16px or more keeps iOS from zooming in when the field gets the focus.
    await expect(parseFloat(getComputedStyle(field).fontSize)).toBeGreaterThanOrEqual(16);
    // The toolbar is inside the sheet, at its foot.
    const toolbar = sheet.querySelector('.ask-ai__toolbar')?.getBoundingClientRect();
    const frame = sheet.getBoundingClientRect();
    await expect(toolbar && toolbar.bottom <= frame.bottom && toolbar.top >= frame.top).toBe(true);
    await expectChoiceKeepsRows(sheet, 'Plan only', 'Go on to implementation');
  },
};

/** The sheet with a typed request and two images. */
export const SheetWithImages: Story = {
  ...PHONE,
  args: { kind: 'sheet', initialText: DRAFT },
  play: async () => {
    await page().findByRole('dialog', { name: 'Ask AI' });
    await attachImages();
  },
};

/** On a phone the thumbnails are about 88px with a 44px remove target, and a tap opens the viewer. */
export const SheetImagesTappable: Story = {
  ...PHONE,
  args: { kind: 'sheet', initialText: DRAFT },
  play: async () => {
    await page().findByRole('dialog', { name: 'Ask AI' });
    await attachImages();
    const open = await page().findByRole('button', { name: 'Preview login.png' });
    await expect(open.offsetWidth).toBeGreaterThanOrEqual(88);
    await expect(open.offsetHeight).toBeGreaterThanOrEqual(88);
    const remove = page().getByRole('button', { name: 'Remove login.png' });
    await expect(remove.offsetWidth).toBeGreaterThanOrEqual(44);
    await expect(remove.offsetHeight).toBeGreaterThanOrEqual(44);
    await userEvent.click(open);
    await page().findByRole('dialog', { name: 'login.png' });
  },
};

/** An image without text in the sheet shows the message above the toolbar. */
export const SheetRequired: Story = {
  ...PHONE,
  play: async ({ args }) => {
    await page().findByRole('dialog', { name: 'Ask AI' });
    await attachImages();
    await userEvent.click(await sendButton());
    await expect(await page().findByRole('alert')).toHaveTextContent('Enter your request.');
    await expect(args.onSubmit).not.toHaveBeenCalled();
  },
};

/** A refused send in the sheet keeps the text and shows the reason. */
export const SheetSendFailed: Story = {
  ...PHONE,
  args: { kind: 'sheet', initialText: DRAFT, onSubmit: failing },
  play: async () => {
    await userEvent.click(await sendButton());
    await expect(await page().findByRole('alert')).toHaveTextContent(
      'The request could not be saved.',
    );
    await expect(page().getByRole('textbox')).toHaveValue(DRAFT);
  },
};

/**
 * Switching between the two choices of a request with no card moves nothing below them: the hint
 * keeps two lines' room whichever choice is picked.
 */
async function expectChoiceKeepsRows(sheet: HTMLElement, plan: string, implement: string) {
  const toolbar = sheet.querySelector('.ask-ai__toolbar') as HTMLElement;
  // Measured against the sheet, which may still be sliding in: the sheet's height and the toolbar's
  // place inside it stay the same.
  const layout = () => {
    const frame = sheet.getBoundingClientRect();
    return { height: frame.height, toolbar: toolbar.getBoundingClientRect().top - frame.top };
  };
  // Let the sheet's opening animation end first, so a busy run measures the settled sheet.
  await Promise.all(sheet.getAnimations({ subtree: true }).map((animation) => animation.finished));
  const before = layout();
  for (const choice of [implement, plan]) {
    await userEvent.click(page().getByRole('radio', { name: choice }));
    await waitFor(() => expect(page().getByRole('radio', { name: choice })).toBeChecked());
    await waitFor(() => expect(layout()).toEqual(before));
  }
}

/** The sheet in Japanese; switching the choice moves no row. */
export const SheetJapanese: Story = {
  ...PHONE,
  args: { kind: 'sheet', initialText: DRAFT },
  globals: { width: 'phone-375', locale: 'ja' },
  play: async () => {
    const sheet = await page().findByRole('dialog', { name: 'AI に依頼' });
    await expectChoiceKeepsRows(sheet, '計画のみ', '実装まで進める');
  },
};

/** The sheet in the dark theme. */
export const SheetDark: Story = {
  ...PHONE,
  args: { kind: 'sheet', initialText: DRAFT },
  globals: { width: 'phone-375', mode: 'dark' },
  play: async () => {
    await expect(await page().findByRole('dialog', { name: 'Ask AI' })).toBeInTheDocument();
  },
};

const closeButton = () => page().findByRole('button', { name: 'Close' });

/** Closing with text asks first; "Keep editing" leaves the input as it was. */
export const DialogCloseAsks: Story = {
  args: { initialText: DRAFT },
  play: async ({ args }) => {
    await userEvent.click(await closeButton());
    await page().findByText('Discard changes?');
    await waitFor(() => expect(page().getByText('Discard changes?')).toBeVisible());
    await userEvent.click(page().getByRole('button', { name: 'Keep editing' }));
    await waitFor(() => expect(page().queryByText('Discard changes?')).toBeNull());
    await expect(page().getByRole('textbox', { name: 'What would you like done?' })).toHaveValue(
      DRAFT,
    );
    await expect(args.onClose).not.toHaveBeenCalled();
  },
};

/** Confirming the question discards the input and closes. */
export const DialogCloseDiscards: Story = {
  args: { initialText: DRAFT },
  play: async ({ args }) => {
    await userEvent.click(await closeButton());
    await userEvent.click(await page().findByRole('button', { name: 'Discard and close' }));
    await waitFor(() => expect(args.onClose).toHaveBeenCalledTimes(1));
  },
};

/** An empty composer closes at once. */
export const DialogCloseEmpty: Story = {
  play: async ({ args }) => {
    await userEvent.click(await closeButton());
    await waitFor(() => expect(args.onClose).toHaveBeenCalledTimes(1));
    await expect(page().queryByText('Discard changes?')).toBeNull();
  },
};

/** The sheet asks before closing too; "Keep editing" keeps the text. */
export const SheetCloseAsks: Story = {
  ...PHONE,
  args: { kind: 'sheet', initialText: DRAFT },
  play: async ({ args }) => {
    await userEvent.click(await closeButton());
    await page().findByText('Discard changes?');
    await waitFor(() => expect(page().getByText('Discard changes?')).toBeVisible());
    await userEvent.click(page().getByRole('button', { name: 'Keep editing' }));
    await waitFor(() => expect(page().queryByText('Discard changes?')).toBeNull());
    await expect(page().getByRole('textbox')).toHaveValue(DRAFT);
    await expect(args.onClose).not.toHaveBeenCalled();
  },
};

/** Confirming in the sheet discards and closes. */
export const SheetCloseDiscards: Story = {
  ...PHONE,
  args: { kind: 'sheet', initialText: DRAFT },
  play: async ({ args }) => {
    await userEvent.click(await closeButton());
    await userEvent.click(await page().findByRole('button', { name: 'Discard and close' }));
    await waitFor(() => expect(args.onClose).toHaveBeenCalledTimes(1));
  },
};

/** The connected dialog the board opens; it sends its own request when it is submitted. */
export const Connected: StoryObj<typeof AskAi> = {
  render: (args) => <AskAi {...args} projectId={PROJECT} onClose={fn()} />,
  play: async () => {
    await expect(await page().findByRole('dialog', { name: 'Ask AI' })).toBeInTheDocument();
  },
};

/** The connected sheet the phone's messages band opens. */
export const ConnectedSheet: StoryObj<typeof AskAiSheet> = {
  render: () => <AskAiSheet projectId={PROJECT} onClose={fn()} />,
  parameters: { storyFrame: 'monitor' },
  globals: { width: 'phone-375' },
  play: async () => {
    await expect(await page().findByRole('dialog', { name: 'Ask AI' })).toBeInTheDocument();
  },
};

const field = () => page().getByRole('textbox', { name: 'What would you like done?' });
const cardButton = () => page().findByRole('button', { name: /^(Card|カード|#\d+)$/ });
const row = (id: number) => page().findByRole('button', { name: new RegExp(`#${id}(?!\\d)`) });
// The dialog fades in, so wait until the text is shown, not only present.
const shown = async (text: RegExp | string) =>
  waitFor(() => expect(page().getByText(text)).toBeVisible());
const open = async () => {
  await expect(await page().findByRole('dialog', { name: /Ask AI|AI に依頼/ })).toBeInTheDocument();
  await userEvent.click(await cardButton());
  await page().findByRole('searchbox');
};
/** Opens the picker and picks one card; the picker closes. */
const choose = async (id: number) => {
  await open();
  await userEvent.click(await row(id));
  await waitFor(() => expect(page().queryByRole('searchbox')).toBeNull());
};
const WITH_CARDS = { initialText: DRAFT, tasks: TASKS, loadQuestion };

/** The picker: a Doing card shows only its agent status, the others only their lane; Done is disabled. */
export const TargetPickerOpen: Story = {
  args: WITH_CARDS,
  play: async () => {
    await open();
    await expect(await row(552)).toHaveTextContent('Running');
    await expect(await row(552)).not.toHaveTextContent('Doing');
    await expect(await row(651)).toHaveTextContent('Paused');
    await expect(await row(640)).toHaveTextContent('Awaiting answer');
    await expect(await row(633)).toHaveTextContent('Idle');
    await expect(await row(648)).toHaveTextContent('Todo');
    await expect(await row(660)).toHaveTextContent('Backlog');
    await expect(await row(559)).toBeDisabled();
  },
};

/** No card: the line says a planning session starts. */
export const TargetNone: Story = {
  args: WITH_CARDS,
  play: async () => shown('Starts a planning session'),
};

/** A Backlog card: saved on the card. */
export const TargetBacklogCard: Story = {
  args: WITH_CARDS,
  play: async () => {
    await choose(660);
    await shown(/Saved on the card/);
    await expect(await cardButton()).toHaveTextContent(/^Card$/);
    await expect(page().getByText('Add more export formats')).toBeVisible();
  },
};

/** A Todo card: the same line as the Backlog; the lane shown is Todo. */
export const TargetTodoCard: Story = {
  args: WITH_CARDS,
  play: async () => {
    await choose(648);
    await shown(/Saved on the card/);
  },
};

/** A Running card: delivered after the next tool call. */
export const TargetDoingRunning: Story = {
  args: WITH_CARDS,
  play: async () => {
    await choose(552);
    await shown(/Delivered to the running session/);
  },
};

/** A Paused card resumes the saved session. */
export const TargetDoingPaused: Story = {
  args: WITH_CARDS,
  play: async () => {
    await choose(651);
    await shown('Resumes the saved session with this note');
  },
};

/** An Idle card resumes the saved session too. */
export const TargetDoingIdle: Story = {
  args: WITH_CARDS,
  play: async () => {
    await choose(633);
    await shown('Resumes the saved session with this note');
  },
};

/** An Awaiting-answer card: the open question is shown small and read-only, and the button reads "Send answer". */
export const TargetDoingAwaitingAnswer: Story = {
  args: WITH_CARDS,
  play: async () => {
    await choose(640);
    await shown(QUESTION);
    await shown('Recorded as the answer to the open question');
    await expect(await page().findByRole('button', { name: 'Send answer' })).toBeVisible();
  },
};

/** The same in Japanese and dark. */
export const TargetAwaitingJapaneseDark: Story = {
  args: WITH_CARDS,
  globals: { locale: 'ja', mode: 'dark' },
  play: async () => {
    await expect(await page().findByRole('dialog', { name: 'AI に依頼' })).toBeInTheDocument();
    await waitFor(() =>
      expect(page().getByRole('textbox', { name: '何をしてほしいですか？' })).toBeVisible(),
    );
    await choose(640);
    await shown('開いている質問への回答として記録します');
    await expect(await page().findByRole('button', { name: '回答する' })).toBeVisible();
  },
};

/** A Done card is listed but cannot be picked; the reason is written on the row. */
export const TargetDoneDisabled: Story = {
  args: WITH_CARDS,
  play: async ({ args }) => {
    await open();
    const done = await row(559);
    await expect(done).toBeDisabled();
    await expect(done).toHaveTextContent('A done card cannot take a note');
    await userEvent.click(done);
    await expect(args.onSubmit).not.toHaveBeenCalled();
    await expect(page().getByRole('searchbox')).toBeVisible();
  },
};

/** A very long title wraps inside its row. */
export const TargetLongTitle: Story = {
  args: { ...WITH_CARDS, tasks: [...TASKS, { id: 702, title: LONG_TITLE, taskStatus: 'todo' }] },
  play: async () => {
    await open();
    await expect(await row(702)).toHaveTextContent('very long title');
  },
};

/** A search with no match says so. */
export const TargetEmptySearch: Story = {
  args: WITH_CARDS,
  play: async () => {
    await open();
    await userEvent.type(await page().findByRole('searchbox'), 'zzz');
    await shown('No matching cards.');
  },
};

/** The cross on the chosen card removes it. */
export const TargetRemove: Story = {
  args: WITH_CARDS,
  play: async () => {
    await choose(552);
    await userEvent.click(await page().findByRole('button', { name: 'Remove the target' }));
    await shown('Starts a planning session');
    await expect(await cardButton()).toHaveTextContent('Card');
  },
};

/** Sending hands the card number over with the text. */
export const TargetSendsCard: Story = {
  args: WITH_CARDS,
  play: async ({ args }) => {
    await choose(552);
    await userEvent.click(await sendButton());
    await waitFor(() =>
      expect(args.onSubmit).toHaveBeenCalledWith(expect.objectContaining({ targetTaskId: 552 })),
    );
  },
};

/** A failed send keeps the text and the card. */
export const TargetSendFailed: Story = {
  args: { ...WITH_CARDS, onSubmit: failing },
  play: async () => {
    await choose(648);
    await userEvent.click(await sendButton());
    await shown('The request could not be saved.');
    await expect(page().getByText('Keep the phone draft')).toBeVisible();
    await expect(field()).toHaveValue(DRAFT);
  },
};

/** On a phone the picker is a second bottom sheet over the composer. */
export const SheetTargetPicker: Story = {
  ...PHONE,
  args: { kind: 'sheet', ...WITH_CARDS },
  play: async () => {
    await open();
    await expect(await row(640)).toHaveTextContent('Awaiting answer');
    await userEvent.click(await row(552));
    await waitFor(() => expect(page().queryByRole('searchbox')).toBeNull());
    await shown(/Delivered to the running session/);
  },
};

/** The sheet with an Awaiting-answer card, in Japanese. */
export const SheetTargetAwaitingJapanese: Story = {
  ...PHONE,
  args: { kind: 'sheet', ...WITH_CARDS },
  globals: { width: 'phone-375', locale: 'ja' },
  play: async () => {
    await waitFor(() =>
      expect(page().getByRole('textbox', { name: '何をしてほしいですか？' })).toBeVisible(),
    );
    await choose(640);
    await shown('開いている質問への回答として記録します');
  },
};

/** A Running card offers a note or a stop: the same size cells; the stop changes the line and the button. */
export const TargetRunningStopChosen: Story = {
  args: WITH_CARDS,
  play: async ({ args }) => {
    await choose(552);
    await expect(await page().findByRole('radio', { name: 'Send note' })).toBeChecked();
    await userEvent.click(await page().findByRole('radio', { name: 'Stop the run' }));
    await shown('Stops the run; the session is kept so you can resume it');
    const stop = await page().findByRole('button', { name: 'Stop and send' });
    await userEvent.click(stop);
    await waitFor(() =>
      expect(args.onSubmit).toHaveBeenCalledWith(
        expect.objectContaining({ targetTaskId: 552, stop: true }),
      ),
    );
  },
};

/** An Awaiting-answer card can also be sent a different request: the question is withdrawn. */
export const TargetAwaitingWithdraw: Story = {
  args: WITH_CARDS,
  play: async ({ args }) => {
    await choose(640);
    await shown(QUESTION);
    await userEvent.click(await page().findByRole('radio', { name: 'Send a different request' }));
    await shown('Withdraws the open question and keeps this as a note on the card');
    await userEvent.click(await sendButton());
    await waitFor(() =>
      expect(args.onSubmit).toHaveBeenCalledWith(
        expect.objectContaining({ targetTaskId: 640, ifAwaiting: 'withdraw' }),
      ),
    );
  },
};

const noTool = fn(async () => {
  throw new Error(
    'The agent that plans the request has no tool set; choose a tool for it in settings, then send the request again.',
  );
});

/** A request with no card cannot start its planning session: the reason shows and the input is kept. */
export const TargetPlanRefused: Story = {
  args: { ...WITH_CARDS, onSubmit: noTool },
  play: async () => {
    await userEvent.click(await sendButton());
    await shown(/plans the request has no tool set/);
    await expect(field()).toHaveValue(DRAFT);
  },
};

/** A request with no card offers planning only (the default) or going on to implementation. */
export const ImplementChosen: Story = {
  args: WITH_CARDS,
  play: async ({ args }) => {
    await expect(await page().findByRole('radio', { name: 'Plan only' })).toBeChecked();
    await userEvent.click(await page().findByRole('radio', { name: 'Go on to implementation' }));
    await shown(
      'Plans it; a small request goes on to implementation, a larger one stops in the Backlog',
    );
    await userEvent.click(await sendButton());
    await waitFor(() =>
      expect(args.onSubmit).toHaveBeenCalledWith(expect.objectContaining({ implement: true })),
    );
  },
};

/** The same choice in Japanese and the dark theme. */
export const ImplementChosenJapaneseDark: Story = {
  args: WITH_CARDS,
  globals: { locale: 'ja', mode: 'dark' },
  play: async () => {
    await expect(await page().findByRole('radio', { name: '計画のみ' })).toBeChecked();
    await userEvent.click(await page().findByRole('radio', { name: '実装まで進める' }));
    await expect(await page().findByRole('radio', { name: '実装まで進める' })).toBeChecked();
  },
};

/** The choice on a phone. */
export const SheetImplementChosen: Story = {
  ...PHONE,
  args: { kind: 'sheet', ...WITH_CARDS },
  play: async () => {
    await userEvent.click(await page().findByRole('radio', { name: 'Go on to implementation' }));
    await expect(await page().findByRole('button', { name: 'Send request' })).toBeVisible();
  },
};

const foldedLine = () => document.querySelector<HTMLElement>('.ask-ai__folded');
const visible = (element: Element | null) =>
  element !== null && getComputedStyle(element).display !== 'none';

/**
 * Raises the touch screen's keyboard marker on the root for the rest of the story, as
 * `watchKeyboardInset` does while a text field has the focus. The story's cleanup lowers it.
 */
function keyboardUp(): () => void {
  document.documentElement.setAttribute('data-text-focus', '');
  return () => document.documentElement.removeAttribute('data-text-focus');
}

/**
 * While the keyboard is up on a phone, the card, its choices and the thumbnails fold into one line,
 * and the field takes their height; the toolbar stays. When the keyboard goes they come back as they
 * were, with the same choice and the same images.
 */
export const SheetTypingFolds: Story = {
  ...PHONE,
  args: { kind: 'sheet', ...WITH_CARDS },
  play: async () => {
    await choose(552);
    await attachImages();
    await expect(visible(foldedLine())).toBe(false);
    const before = field().getBoundingClientRect().height;
    const down = keyboardUp();
    try {
      await waitFor(() => expect(visible(foldedLine())).toBe(true));
      await expect(foldedLine()).toHaveTextContent('#552');
      await expect(foldedLine()).toHaveTextContent('Send note');
      await expect(foldedLine()).toHaveTextContent('2 images');
      await expect(page().queryByRole('button', { name: 'Remove login.png' })).toBeNull();
      await expect(page().queryByRole('radio', { name: 'Stop the run' })).toBeNull();
      await expect(page().getByRole('button', { name: 'Image' })).toBeVisible();
      await expect(await sendButton()).toBeVisible();
      // The card row, the two choice cells, the preview line and the 88px thumbnails give their room.
      await expect(field().getBoundingClientRect().height).toBeGreaterThan(before + 150);
    } finally {
      down();
    }
    await expect(await page().findByRole('button', { name: 'Remove login.png' })).toBeVisible();
    await expect(page().getByRole('radio', { name: 'Send note' })).toBeChecked();
    await expect(visible(foldedLine())).toBe(false);
  },
};

/** The folded line in Japanese and the dark theme, with a stop chosen. */
export const SheetTypingFoldsJapaneseDark: Story = {
  ...PHONE,
  args: { kind: 'sheet', ...WITH_CARDS },
  globals: { width: 'phone-375', locale: 'ja', mode: 'dark' },
  play: async () => {
    await choose(552);
    await userEvent.click(await page().findByRole('radio', { name: '実行を止める' }));
    await attachImages();
    keyboardUp();
    await expect(foldedLine()).toHaveTextContent('画像 2 枚');
    await expect(foldedLine()).toHaveTextContent('実行を止める');
    await expect(visible(foldedLine())).toBe(true);
  },
  // Lowers the marker when the story is left, so the shot can be looked at in Storybook first.
  beforeEach: () => () => document.documentElement.removeAttribute('data-text-focus'),
};

/** With no card the folded line names the choice in effect, at the narrowest phone. */
export const SheetTypingFoldsNoCard: Story = {
  ...PHONE,
  args: { kind: 'sheet', ...WITH_CARDS },
  globals: { width: 'phone-320', locale: 'en' },
  play: async () => {
    await userEvent.click(await page().findByRole('radio', { name: 'Go on to implementation' }));
    keyboardUp();
    await waitFor(() => expect(visible(foldedLine())).toBe(true));
    await expect(foldedLine()).toHaveTextContent('Go on to implementation');
    await expect(foldedLine()).not.toHaveTextContent('#');
    await expect(await sendButton()).toBeVisible();
  },
  beforeEach: () => () => document.documentElement.removeAttribute('data-text-focus'),
};

/** Answering a question on a phone: the folded sheet keeps the question, clamped, above its line. */
export const SheetTypingFoldsKeepsQuestion: Story = {
  ...PHONE,
  args: { kind: 'sheet', ...WITH_CARDS },
  play: async () => {
    await choose(640);
    keyboardUp();
    await waitFor(() => expect(visible(foldedLine())).toBe(true));
    await waitFor(() => expect(foldedLine()).toHaveTextContent(QUESTION));
    await expect(foldedLine()).toHaveTextContent('Answer the question');
    await expect(page().getByRole('button', { name: 'Send answer' })).toBeVisible();
  },
  beforeEach: () => () => document.documentElement.removeAttribute('data-text-focus'),
};

/** The same in Japanese and the dark theme. */
export const SheetTypingFoldsKeepsQuestionJapaneseDark: Story = {
  ...PHONE,
  args: { kind: 'sheet', ...WITH_CARDS },
  globals: { width: 'phone-375', locale: 'ja', mode: 'dark' },
  play: async () => {
    await choose(640);
    keyboardUp();
    await waitFor(() => expect(visible(foldedLine())).toBe(true));
    await waitFor(() => expect(foldedLine()).toHaveTextContent(QUESTION));
    await expect(foldedLine()).toHaveTextContent('質問に答える');
  },
  beforeEach: () => () => document.documentElement.removeAttribute('data-text-focus'),
};

/** The PC dialog never folds: a keyboard marker leaves the card and the thumbnails in place. */
export const DialogTypingDoesNotFold: Story = {
  args: WITH_CARDS,
  play: async () => {
    await choose(552);
    await attachImages();
    const down = keyboardUp();
    try {
      await expect(page().getByRole('radio', { name: 'Send note' })).toBeVisible();
      await expect(page().getByRole('button', { name: 'Remove login.png' })).toBeVisible();
      await expect(foldedLine()).toBeNull();
    } finally {
      down();
    }
  },
};

/** The stop choice on a phone. */
export const SheetTargetStopChosen: Story = {
  ...PHONE,
  args: { kind: 'sheet', ...WITH_CARDS },
  play: async () => {
    await choose(552);
    await userEvent.click(await page().findByRole('radio', { name: 'Stop the run' }));
    await shown('Stops the run; the session is kept so you can resume it');
    await expect(await page().findByRole('button', { name: 'Stop and send' })).toBeVisible();
  },
};

function storyAgent(id: string, name: string, over: Partial<Agent> = {}): Agent {
  return {
    id,
    name,
    roles: { planning: true, execution: true },
    maxSessions: 1,
    tool: 'claude-code',
    archivedAt: null,
    connection: null,
    ...over,
  };
}
const AGENTS: Agent[] = [
  storyAgent('A-1', 'Aoi'),
  storyAgent('A-2', 'Ren', { roles: { planning: false, execution: true }, tool: 'codex' }),
  storyAgent('A-3', 'Mio', { tool: null }),
];
const WITH_AGENTS = { ...WITH_CARDS, loadAgents: async () => AGENTS };
const agentChip = () => page().findByRole('button', { name: /^(Agent|エージェント): / });
/** Opens the drawer of the agents and chooses one of its rows. */
const chooseAgent = async (name: RegExp) => {
  await userEvent.click(await agentChip());
  await userEvent.click(await page().findByRole('radio', { name }));
};

/** The toolbar's controls from the left, and the send button right of them all. */
async function toolbarControls() {
  const image = page().getByRole('button', { name: /^(Image|画像)$/ });
  const card = page().getByRole('button', { name: /^(Card|カード)$/ });
  const agent = await agentChip();
  const send = await sendButton();
  return { image, card, agent, send };
}

/**
 * The sheet at a phone's width. The sheet is drawn over the whole test page, not inside the story
 * frame, so the page may be wider than a phone; this narrows the sheet itself, which is what the
 * toolbar's container query reads. Returns the undo.
 */
async function atPhoneWidth(): Promise<() => void> {
  const sheet = await page().findByRole('dialog', { name: /Ask AI|AI に依頼/ });
  const before = sheet.style.width;
  sheet.style.width = '375px';
  return () => {
    sheet.style.width = before;
  };
}

/**
 * At a phone's width, the controls shown share the width left of the send button equally, in order,
 * each whole.
 */
async function expectEqualAtPhone(controls: HTMLElement[], send: HTMLElement) {
  const undo = await atPhoneWidth();
  try {
    await expectInOrderAndWhole([...controls, send]);
    const widths = controls.map((control) => control.getBoundingClientRect().width);
    for (const width of widths) await expect(Math.abs(width - (widths[0] ?? 0))).toBeLessThan(1);
  } finally {
    undo();
  }
}

/** Each control shows its icon and label whole, inside the toolbar, and none overlaps the next. */
async function expectInOrderAndWhole(controls: HTMLElement[]) {
  const toolbar = controls[0]?.closest('.ask-ai__toolbar') as HTMLElement;
  const frame = toolbar.getBoundingClientRect();
  let right = frame.left;
  for (const control of controls) {
    const box = control.getBoundingClientRect();
    await expect(box.left).toBeGreaterThanOrEqual(right - 0.5);
    await expect(box.right).toBeLessThanOrEqual(frame.right + 0.5);
    await expect(control.scrollWidth).toBeLessThanOrEqual(control.clientWidth + 1);
    right = box.right;
  }
}

/**
 * A request with no card names the agent that plans it: the agent sits in the toolbar right of the
 * "Card" button and shows the planning default; pressing it opens a drawer of the agents with a tool.
 * Choosing another sends it; leaving the default sends none.
 */
export const PlanAgentChosen: Story = {
  args: WITH_AGENTS,
  play: async ({ args }) => {
    await expect(await agentChip()).toHaveTextContent('Aoi');
    const { image, card, agent, send } = await toolbarControls();
    await expectInOrderAndWhole([image, card, agent, send]);
    await userEvent.click(await agentChip());
    const drawer = await page().findByRole('dialog', { name: 'Agent' });
    await expect(within(drawer).getAllByRole('radio')).toHaveLength(2);
    await expect(within(drawer).getByRole('radio', { name: /Aoi/ })).toHaveAttribute(
      'aria-checked',
      'true',
    );
    await userEvent.click(within(drawer).getByRole('radio', { name: /Ren/ }));
    await expect(await agentChip()).toHaveTextContent('Ren');
    await userEvent.click(await sendButton());
    await waitFor(() =>
      expect(args.onSubmit).toHaveBeenCalledWith(expect.objectContaining({ agentId: 'A-2' })),
    );
  },
};

/** The chip and its drawer in Japanese and the dark theme. */
export const PlanAgentJapaneseDark: Story = {
  args: WITH_AGENTS,
  globals: { locale: 'ja', mode: 'dark' },
  play: async () => {
    await userEvent.click(await agentChip());
    await expect(await page().findByRole('radio', { name: /Aoi（既定）/ })).toBeInTheDocument();
  },
};

/** No agent has the planning role: sending waits for a choice, and the line points to the settings. */
export const PlanAgentMissing: Story = {
  args: {
    ...WITH_CARDS,
    loadAgents: async () => [AGENTS[1] as Agent],
  },
  play: async () => {
    await shown(/No agent has the planning role/);
    await expect(await sendButton()).toBeDisabled();
    await chooseAgent(/Ren/);
    await expect(await sendButton()).toBeEnabled();
  },
};

/**
 * A request to a card goes to the card's agent: the chip shows it, and pressing it says at the top of
 * the screen why it cannot be changed, without opening the drawer. Clearing the card brings back the
 * planning agent.
 */
export const CardAgentShown: Story = {
  args: WITH_AGENTS,
  play: async () => {
    await agentChip();
    await choose(648);
    const chip = await page().findByRole('button', { name: 'Agent: Ren' });
    await expect(chip).toHaveTextContent('Codex');
    await expect(await cardButton()).toHaveTextContent(/^Card$/);
    await userEvent.click(chip);
    await expect(await page().findByRole('status')).toHaveTextContent(
      "The card already has an agent, so it can't be changed here.",
    );
    await expect(page().queryByRole('radio', { name: /Aoi/ })).toBeNull();
    await choose(660);
    await expect(await page().findByRole('button', { name: 'Agent: Mio' })).toBeVisible();
  },
};

/** The same notice in Japanese and the dark theme. */
export const CardAgentLockedJapaneseDark: Story = {
  args: WITH_AGENTS,
  globals: { locale: 'ja', mode: 'dark' },
  play: async () => {
    await agentChip();
    await choose(648);
    await userEvent.click(await page().findByRole('button', { name: 'エージェント: Ren' }));
    await expect(await page().findByRole('status')).toHaveTextContent(
      'エージェントがタスクに設定済みのため変更できません。',
    );
  },
};

/** Removing the card brings back the planning agent and its drawer. */
export const CardAgentCleared: Story = {
  args: WITH_AGENTS,
  play: async () => {
    await agentChip();
    await choose(648);
    await page().findByRole('button', { name: 'Agent: Ren' });
    await userEvent.click(page().getByRole('button', { name: 'Remove the target' }));
    await chooseAgent(/Ren/);
    await expect(await agentChip()).toHaveAccessibleName('Agent: Ren');
  },
};

/**
 * On a phone the three controls share the width left of the send button equally and stay whole; the
 * agent stays in the toolbar while the keyboard is up.
 */
export const SheetPlanAgent: Story = {
  ...PHONE,
  args: { kind: 'sheet', ...WITH_AGENTS },
  play: async () => {
    await chooseAgent(/Ren/);
    await expect(await agentChip()).toBeVisible();
    const { image, card, agent, send } = await toolbarControls();
    await expectEqualAtPhone([image, card, agent], send);
    const down = keyboardUp();
    try {
      await waitFor(() => expect(visible(foldedLine())).toBe(true));
      await expect(await agentChip()).toHaveTextContent('Ren');
      await expect(await agentChip()).toBeVisible();
      await expect(await sendButton()).toBeVisible();
    } finally {
      down();
    }
  },
};

/** The phone sheet in Japanese and the dark theme: the same three equal controls. */
export const SheetPlanAgentJapaneseDark: Story = {
  ...PHONE,
  args: { kind: 'sheet', ...WITH_AGENTS },
  globals: { ...PHONE.globals, locale: 'ja', mode: 'dark' },
  play: async () => {
    const { image, card, agent, send } = await toolbarControls();
    await expectEqualAtPhone([image, card, agent], send);
  },
};

/** With a card picked the card's agent takes the agent's place, and the three still share the width. */
export const SheetCardAgent: Story = {
  ...PHONE,
  args: { kind: 'sheet', ...WITH_AGENTS },
  play: async () => {
    await agentChip();
    await choose(648);
    await page().findByRole('button', { name: 'Agent: Ren' });
    const { image, card, agent, send } = await toolbarControls();
    await expect(card).toHaveTextContent(/^Card$/);
    await expectEqualAtPhone([image, card, agent], send);
  },
};
