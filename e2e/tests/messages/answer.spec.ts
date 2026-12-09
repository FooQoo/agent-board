import { answerButton, answerDialog, answerNote, answerSend, fillAnswer, laterButton, openAnswer, pressSend, send } from '../../helpers/answer';
import { closeMessages } from '../../helpers/answer-flow';
import { askArgs, cliOk, decisionJson, mainProject } from '../../helpers/cli';
import { expect, test, type Page } from '../../helpers/fixtures';
import { expectHistoryNote } from '../../helpers/history';
import { ask, askNote, openFreshBoard, show } from '../../helpers/questions';

// Answering a question in the dialog its card opens, on the real page and the real CLI: the card shows only a
// button, and the question, the options, and the note are in the dialog. Each test starts from the reset board.

const lane = (page: Page, name: string) => page.getByRole('region', { name });
const task = (page: Page, id: number) => page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });

const compat = 'Keep compatibility (recommended)';
const waiting12 = 'Waiting for confirmation on how to replace a board.';

test.beforeEach(async ({ page }) => {
  await openFreshBoard(page);
});

test('the card shows only a button; a choice alone answers, the card goes Idle, and the history keeps it', async ({ page }) => {
  ask(13, 'First question?');
  await expect(answerButton(page, 13)).toHaveText('Answer the question');
  // The card shows no question text, options, or note field.
  await expect(lane(page, 'Doing').getByText('First question?')).toHaveCount(0);
  await expect(lane(page, 'Doing').getByRole('textbox')).toHaveCount(0);
  await expect(lane(page, 'Doing').getByRole('radio')).toHaveCount(0);

  // A question with options needs one of them chosen before it can be sent.
  const dialog = await openAnswer(page, 13);
  await expect(answerSend(page)).toBeDisabled();
  await fillAnswer(dialog, { choice: 'Plan A' });
  await expect(answerSend(page)).toBeEnabled();
  await send(page);
  await closeMessages(page);
  await expect(answerButton(page, 13)).toHaveCount(0);
  expect(show(13)).toMatchObject({ agentStatus: 'idle', pendingRequestId: null });
  expectHistoryNote(show(13).history.at(-1), ['First question?', 'Plan A']);
  await expect(lane(page, 'Doing').getByRole('button', { name: /^#13 AI Idle / })).toBeVisible();
});

test('a question without options is answered with a note alone, and is sent only once there is text', async ({ page }) => {
  askNote(13, 'Second question?');
  const dialog = await openAnswer(page, 13);
  await expect(answerSend(page)).toBeDisabled();
  await fillAnswer(dialog, { text: 'Only a note.' });
  await send(page);
  await closeMessages(page);
  expectHistoryNote(show(13).history.at(-1), ['Second question?', 'Only a note.']);
  expect(show(13).history.at(-1)).not.toHaveProperty('choiceId');
  expect(show(13)).toMatchObject({ agentStatus: 'idle', pendingRequestId: null });
});

test('a choice and a note together are sent as one answer', async ({ page }) => {
  ask(13, 'Third question?');
  await expect(answerButton(page, 13)).toBeVisible();
  await fillAnswer(await openAnswer(page, 13), { choice: 'Plan B', text: 'Both, then.' });
  await send(page);
  await closeMessages(page);
  expectHistoryNote(show(13).history.at(-1), ['Third question?', 'Plan B', 'Both, then.']);
});

test('a note alone is enough for a question with options, and a blank note is no answer', async ({ page }) => {
  ask(13, 'Ready?');
  await openAnswer(page, 13);
  await expect(answerSend(page)).toBeDisabled();
  await answerNote(page).fill('   ');
  await expect(answerSend(page)).toBeDisabled();
  await answerNote(page).fill('Neither of them.');
  await expect(answerSend(page)).toBeEnabled();
  await send(page);
  await closeMessages(page);
  expectHistoryNote(show(13).history.at(-1), ['Ready?', 'Neither of them.']);
});

test('answering the waiting card moves it to Paused, and its history shows the answer', async ({ page }) => {
  await task(page, 12).click();
  const panel = page.getByRole('complementary', { name: 'Task details' });
  // The details do not repeat the question; the card's button opens it in the dialog.
  await expect(panel.getByRole('region', { name: 'The agent is waiting for your answer' })).toHaveCount(0);
  await expect(answerButton(page, 12)).toHaveText('Answer the question');

  const dialog = await openAnswer(page, 12);
  await expect(dialog).toContainText(waiting12);
  await fillAnswer(dialog, { choice: compat, text: 'Keep the current name.\nDo not migrate.' });
  await send(page);
  await closeMessages(page);

  // The card is Paused (the agent has not taken the answer in yet) without a button, and the answer is in the history.
  await expect(answerButton(page, 12)).toHaveCount(0);
  await expect(lane(page, 'Doing').getByRole('button', { name: /^#12 AI Paused 0\/1 Restore a board from JSON / })).toBeVisible();
  await panel.getByRole('tab', { name: /^History/ }).click();
  const newest = panel.getByRole('tabpanel').getByRole('listitem').first();
  await expect(newest).toContainText('Do not migrate.');
  expect(show(12)).toMatchObject({ agentStatus: 'paused', pendingReason: null, pendingRequestId: null });
  expectHistoryNote(show(12).history.at(-1), [waiting12, compat, 'Keep the current name.\nDo not migrate.']);
});

test('Later closes the dialog without answering and keeps nothing, and the board keeps updating', async ({ page }) => {
  ask(13, 'Keep me?');
  const dialog = await openAnswer(page, 13);
  // Clear is offered only while there is input.
  await expect(dialog.getByRole('button', { name: 'Clear', exact: true })).toHaveCount(0);
  await answerNote(page).fill('Half an answer.');
  await expect(dialog.getByRole('button', { name: 'Clear', exact: true })).toBeVisible();
  await laterButton(page).click();
  await expect(dialog).toBeHidden();
  await expect(answerButton(page, 13)).toHaveText('Answer the question');

  // A change made through the CLI shows up, and nothing was sent.
  cliOk(mainProject, ['add', 'Added while a question was open']);
  await expect(lane(page, 'Todo').getByText('Added while a question was open')).toBeVisible({ timeout: 15_000 });
  expect(show(13).awaitingAnswer).toBe(true);

  // The typed note is not kept: the question opens empty again, and Clear removes what is typed.
  await openAnswer(page, 13);
  await expect(answerNote(page)).toHaveValue('');
  await answerNote(page).fill('Another half.');
  await answerDialog(page).getByRole('button', { name: 'Clear', exact: true }).click();
  await expect(answerNote(page)).toHaveValue('');
  await page.keyboard.press('Escape');
  await expect(answerDialog(page)).toBeHidden();
  expect(show(13).awaitingAnswer).toBe(true);
});

test('a failed send keeps the input, and the retry sends the same answer', async ({ page }) => {
  ask(13, 'Will it fail?');
  const bodies: string[] = [];
  let fail = true;
  await page.route('**/api/projects/*/messages/answers', async (route) => {
    bodies.push(route.request().postData() ?? '');
    if (fail) {
      return route.fulfill({ status: 500, contentType: 'application/json', body: JSON.stringify({ error: { code: 'database_error', reason: 'busy' } }) });
    }
    return route.fallback();
  });
  const dialog = await openAnswer(page, 13);
  await dialog.getByRole('radio', { name: 'Plan B' }).check();
  await answerNote(page).fill('Same answer, twice.');
  await pressSend(page);
  await expect(dialog.getByRole('alert')).toContainText('It could not be sent. Try again.');
  // The dialog still holds the answer, and nothing changed.
  await expect(dialog).toContainText('Plan B');
  await expect(dialog).toContainText('Same answer, twice.');
  expect(show(13).awaitingAnswer).toBe(true);

  fail = false;
  await send(page);
  await expect(dialog.getByRole('region', { name: 'Your answer' })).toHaveCount(0);
  expect(bodies).toHaveLength(2);
  expect(JSON.parse(bodies[1])).toEqual(JSON.parse(bodies[0]));
  expectHistoryNote(show(13).history.at(-1), ['Will it fail?', 'Plan B', 'Same answer, twice.']);
});

test('while the answer is being sent the dialog is locked, and it is sent once', async ({ page }) => {
  ask(13, 'Is it slow?');
  let release!: () => void;
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  let posts = 0;
  await page.route('**/api/projects/*/messages/answers', async (route) => {
    posts += 1;
    await gate;
    return route.fallback();
  });
  const dialog = await openAnswer(page, 13);
  await fillAnswer(dialog, { choice: 'Plan A', text: 'My answer.' });
  await pressSend(page);
  const send = dialog.getByRole('button', { name: 'Send answer' });
  await expect(send).toBeDisabled();
  await expect(send).toHaveAttribute('aria-busy', 'true');
  await expect(answerNote(page)).toBeDisabled();
  expect(posts).toBe(1);
  release();
  await expect(dialog.getByRole('region', { name: 'Your answer' })).toHaveCount(0);
  expect(posts).toBe(1);
  expect(show(13)).toMatchObject({ agentStatus: 'idle', pendingRequestId: null });
  expectHistoryNote(show(13).history.at(-1), ['Is it slow?', 'Plan A', 'My answer.']);
});

/** A person's move drops the old question of #12; the agent then runs again and asks something else. */
function askAgain(reason: string): void {
  // The agent withdraws the open question before it asks a new one.
  const open = show(12).pendingRequestId;
  if (open) cliOk(mainProject, ['message', 'withdraw', open, '--actor', 'ai']);
  cliOk(mainProject, ['mv', '12', 'todo', '--actor', 'human', '--reason', 'Back to Todo.']);
  cliOk(mainProject, ['mv', '12', 'doing', '--actor', 'human', '--reason', 'Doing again.']);
  cliOk(mainProject, ['state', '12', 'running', '--actor', 'ai', '--reason', 'Moving on.']);
  cliOk(mainProject, askArgs('12', decisionJson(reason)));
}

test('when the agent asks something else while the dialog is open, the old question leaves it and the new one is answered on its own', async ({ page }) => {
  const dialog = await openAnswer(page, 12);
  await fillAnswer(dialog, { choice: compat, text: 'An answer to the old question.' });
  const oldRequest = show(12).pendingRequestId;

  askAgain('A different question now.');
  expect(show(12).pendingRequestId).not.toBe(oldRequest);

  // The old question is gone from the dialog, which shows the list with the new question.
  await expect(dialog.getByRole('region', { name: 'Your answer' })).toHaveCount(0);
  await expect(answerSend(page)).toHaveCount(0);
  await dialog.getByRole('button', { name: /^Question AI .*A different question now\./ }).click();
  await expect(dialog).toContainText('A different question now.');
  await expect(answerNote(page)).toHaveValue('');
  await fillAnswer(dialog, { choice: 'Plan A', text: 'An answer to the new question.' });
  await send(page);
  expectHistoryNote(show(12).history.at(-1), ['A different question now.', 'An answer to the new question.']);
  expect(show(12).history.filter((event) => event.reason.includes('An answer to the old question.'))).toHaveLength(0);
});

test('an answer sent from a page that missed the new question is refused by the server and not saved', async ({ page }) => {
  const dialog = await openAnswer(page, 12);
  await fillAnswer(dialog, { choice: compat, text: 'An answer to the old question.' });

  // This page cannot refresh its board, so it still shows the old question when the agent asks again.
  await page.route('**/api/projects/*/summary', (route) => route.abort());
  askAgain('A different question now.');
  await expect(dialog).toContainText(waiting12);
  const answered = page.waitForResponse((response) => response.url().endsWith('/messages/answers'));
  await pressSend(page);
  expect((await answered).status()).toBe(409);
  await expect(dialog.getByRole('alert')).toContainText('This question was answered elsewhere or withdrawn.');
  // Nothing was saved: still waiting, now with the new question.
  expect(show(12)).toMatchObject({ awaitingAnswer: true, pendingReason: 'A different question now.' });
  expect(show(12).history.filter((event) => event.reason.includes('An answer to the old question.'))).toHaveLength(0);

  // Once the board can be read, the dialog no longer offers the old question.
  await page.unroute('**/api/projects/*/summary');
  cliOk(mainProject, ['add', 'Triggers a refresh']);
  await expect(dialog.getByRole('button', { name: /^Question AI .*A different question now\./ })).toBeVisible();
  await expect(answerSend(page)).toHaveCount(0);
});

test('a withdrawn question leaves the open dialog and cannot be answered', async ({ page }) => {
  const request = ask(13, 'Will this stay?');
  const dialog = await openAnswer(page, 13);
  await answerNote(page).fill('Typed before it was withdrawn.');

  // The agent withdraws the question while the dialog is open: the dialog shows the list, where the question is closed.
  cliOk(mainProject, ['message', 'withdraw', request, '--actor', 'ai']);
  await expect(dialog.getByRole('region', { name: 'Your answer' })).toHaveCount(0);
  await expect(dialog.getByRole('button', { name: 'Send answer' })).toHaveCount(0);
  await expect(dialog.getByText('Will this stay?')).toBeVisible();
  expect(show(13)).toMatchObject({ agentStatus: 'idle', pendingRequestId: null });

  await page.keyboard.press('Escape');
  await expect(dialog).toBeHidden();
  await expect(answerButton(page, 13)).toHaveCount(0);
});

test('a long question reads in full in the dialog and does not put its text on the card', async ({ page }) => {
  const lines = Array.from({ length: 14 }, (_, index) => `Line ${index + 1} of a long question about the release plan.`);
  ask(13, lines.join('\n'));
  await expect(answerButton(page, 13)).toBeVisible();
  await expect(lane(page, 'Doing').getByText('Line 1 of a long question')).toHaveCount(0);

  const dialog = await openAnswer(page, 13);
  await expect(dialog).toContainText('Line 1 of a long question about the release plan.');
  await expect(dialog).toContainText('Line 14 of a long question about the release plan.');
  await expect(answerNote(page)).toBeVisible();
  await expect(answerSend(page)).toBeVisible();
});
