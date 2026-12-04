import type { Page } from '@playwright/test';
import {
  answerButton,
  answerDialog,
  askItem,
  fillAnswer,
  listRow,
  messageBand,
  messageList,
  messagesItem,
  openListButton,
  openMessageList,
  openQuestionCount,
  phoneBar,
  send,
} from '../../helpers/answer';
import { closeMessages } from '../../helpers/answer-flow';
import { askArgs, cliOk, decisionJson, listTasks, mainProject } from '../../helpers/cli';
import { expect, test } from '../../helpers/fixtures';
import { expectHistoryNote } from '../../helpers/history';
import { ask, messagesOf, openFreshBoard, show } from '../../helpers/questions';
import { readBoardAfterReset } from '../../helpers/ui';

// The Messages band (the bar on a phone) and the list of questions: what they count, how a row opens, and which
// messages are listed. One app serves both layouts: below 768px the board shows the phone screen with its bottom
// bar, at and above it the lanes with the band. Each test starts from the reset board.

const PHONE = { width: 390, height: 844 };

const band = messageBand;
const chip = (page: Page, name: RegExp) => band(page).getByRole('listitem').filter({ hasText: name });

/** The open questions of the fixture board are withdrawn, so the project has none. */
function withdrawOpenQuestions(): void {
  const listed = JSON.parse(cliOk(mainProject, ['message', 'ls', '--type', 'question', '--status', 'open', '--json']).stdout) as {
    messages: { id: string }[];
  };
  for (const { id } of listed.messages) cliOk(mainProject, ['message', 'withdraw', id, '--actor', 'ai']);
}

for (const [name, viewport] of [
  ['desktop', { width: 1280, height: 900 }],
  ['phone', PHONE],
] as const) {
  test.describe(`at ${name} width`, () => {
    test.use({ viewport, hasTouch: name === 'phone', isMobile: name === 'phone' });

    test.beforeEach(async ({ page }) => {
      await openFreshBoard(page);
    });

    test(`the ${name === 'phone' ? 'bottom bar' : 'band'} shows the counts, the list opens and closes, and a reload starts it closed`, async ({ page }) => {
      // The fixture's open question is counted.
      if (name === 'phone') {
        await expect(phoneBar(page)).toBeVisible();
        await expect(band(page)).toHaveCount(0);
        await expect.poll(() => openQuestionCount(page)).toBeGreaterThan(0);
        // Ask sits in the middle of the bar, and the list has no Ask entry of its own.
        await expect(askItem(page)).toBeVisible();
      } else {
        await expect(band(page)).toBeVisible();
        await expect(chip(page, /^AI's questions/)).toContainText(/^AI's questions [1-9]/);
        await expect(chip(page, /^Your requests/)).toHaveText(/^Your requests 0$/);
        await expect(band(page).getByRole('button', { name: 'Ask AI' })).toHaveCount(0);
      }
      await expect(messageList(page)).toHaveCount(0);

      const list = await openMessageList(page);
      await expect(list.getByRole('tab', { name: /^AI's questions/ })).toBeVisible();
      await expect(list.getByRole('tab', { name: /^Your requests/ })).toBeVisible();
      await expect(list.getByRole('button', { name: /^Ask/ })).toHaveCount(0);
      await page.keyboard.press('Escape');
      await expect(messageList(page)).toBeHidden();

      // A reload does not remember anything: the list starts closed again.
      await openMessageList(page);
      await page.reload();
      await expect(openListButton(page)).toBeVisible();
      await expect(messageList(page)).toHaveCount(0);
    });

    test('with no message the counts are 0 and the list opens empty; a question that arrives is counted and opens nothing', async ({ page }) => {
      withdrawOpenQuestions();
      if (name === 'phone') {
        // Messages has no number at 0.
        await expect(messagesItem(page)).toHaveAttribute('aria-label', /^(Messages|メッセージ)$/);
      } else {
        await expect(chip(page, /^AI's questions/)).toHaveText(/^AI's questions 0$/);
        await expect(chip(page, /^Your requests/)).toHaveText(/^Your requests 0$/);
      }
      await expect(openListButton(page)).toBeEnabled();

      // An empty list opens, and closes without a change.
      const list = await openMessageList(page);
      await expect(list.getByRole('tab', { name: /^AI's questions 0/ })).toBeVisible();
      await expect(list.getByRole('tab', { name: /^Your requests 0/ })).toBeVisible();
      await page.keyboard.press('Escape');
      await expect(messageList(page)).toBeHidden();

      // A question that arrives is counted at once, and nothing opens by itself.
      cliOk(mainProject, ['--json', ...askArgs('13', decisionJson('Which way?'))]);
      await expect.poll(() => openQuestionCount(page)).toBe(1);
      await expect(messageList(page)).toHaveCount(0);
    });

    test('a question picked in the list opens only that question, and Send answer answers it alone', async ({ page }) => {
      // The fixture's #12 already waits on a question; #13 gets a second one.
      await expect.poll(() => openQuestionCount(page)).toBeGreaterThan(0);
      const before = await openQuestionCount(page);
      cliOk(mainProject, ['--json', ...askArgs('13', decisionJson('Which way?'))]);
      await expect.poll(() => openQuestionCount(page)).toBe(before + 1);

      const list = await openMessageList(page);
      await list.getByRole('button', { name: /Which way\?/ }).click();
      const dialog = answerDialog(page);
      await expect(dialog.getByRole('region', { name: 'Your answer' })).toBeVisible();
      // One question, one Send answer: there is no Next, no Review and send, and no Send all.
      await expect(dialog.getByRole('button', { name: 'Send answer', exact: true })).toBeVisible();
      await expect(dialog.getByRole('button', { name: 'Next', exact: true })).toHaveCount(0);
      await expect(dialog.getByRole('button', { name: 'Review and send', exact: true })).toHaveCount(0);
      await expect(dialog.getByRole('button', { name: 'Send all', exact: true })).toHaveCount(0);
      await fillAnswer(dialog, { choice: 'Plan A', text: 'Only this one.' });
      await send(page);
      await closeMessages(page);

      // Only #13 was answered; #12 still waits, and the count dropped by one.
      expect(show(13)).toMatchObject({ agentStatus: 'idle', pendingRequestId: null });
      expect(show(12).awaitingAnswer).toBe(true);
      await expect.poll(() => openQuestionCount(page)).toBe(before);
      await expect(answerButton(page, 12)).toBeVisible();
    });
  });
}

test.describe('on the PC board', () => {
  test.beforeEach(async ({ page }) => {
    await openFreshBoard(page);
  });

  test('the band and the list show the open questions, and each is answered on its own', async ({ page }) => {
    // The fresh board already has one waiting card, #12.
    await expect(band(page).getByRole('listitem').first()).toHaveText(/^AI's questions 1$/);
    ask(13, 'Which way for #13?');
    await expect(band(page).getByRole('listitem').first()).toHaveText(/^AI's questions 2$/);

    const list = await openMessageList(page);
    await expect(list.getByRole('tab', { name: /^AI's questions 2$/ })).toBeVisible();
    const rows = list.getByRole('button', { name: /^Question AI/ });
    await expect(rows).toHaveCount(2);
    await expect(listRow(page, /Which way for #13\?/)).toContainText('Unanswered');

    // Opening a row shows that question in the same dialog; the first is answered and the list comes back.
    await listRow(page, /Which way for #13\?/).click();
    await expect(answerDialog(page)).toContainText('Blocked until you reply: #13');
    await fillAnswer(answerDialog(page), { choice: 'Plan A', text: 'Replace it.' });
    await send(page);
    await expect(messageList(page).getByRole('tab', { name: /^AI's questions 1$/ })).toBeVisible();
    // The answered question stays listed, not counted, until an agent takes the answer in.
    await expect(rows).toHaveCount(2);
    await expect(listRow(page, /Which way for #13\?/)).toContainText('Answered, waiting for an AI');
    expect(show(13)).toMatchObject({ agentStatus: 'idle', pendingRequestId: null });
    expect(show(12).awaitingAnswer).toBe(true);
    expectHistoryNote(show(13).history.at(-1), ['Which way for #13?', 'Plan A', 'Replace it.']);

    // Answering the other one leaves nothing waiting for the person.
    await rows.filter({ hasText: 'Unanswered' }).click();
    await fillAnswer(answerDialog(page), { choice: 'Allow breaking changes' });
    await send(page);
    await expect(messageList(page).getByRole('tab', { name: /^AI's questions 0$/ })).toBeVisible();
    await expect(rows.filter({ hasText: 'Unanswered' })).toHaveCount(0);
    await closeMessages(page);
    await expect(band(page).getByRole('listitem').first()).toContainText(/AI's questions\s*0/);
    expect(show(12)).toMatchObject({ agentStatus: 'paused', pendingRequestId: null });
  });

  test('a count in the band opens the list on its own tab', async ({ page }) => {
    cliOk(mainProject, ['message', 'send', '--actor', 'human', '--text=Add a reset link to the login page.']);
    await readBoardAfterReset(page);

    await band(page).getByRole('button', { name: /^Your requests/ }).click();
    await expect(messageList(page).getByRole('tab', { name: /^Your requests/ })).toHaveAttribute('aria-selected', 'true');
    await page.keyboard.press('Escape');
    await expect(messageList(page)).toBeHidden();

    await band(page).getByRole('button', { name: /^AI's questions/ }).click();
    await expect(messageList(page).getByRole('tab', { name: /^AI's questions/ })).toHaveAttribute('aria-selected', 'true');
  });

  test('the latest ten finished questions are listed first, and scrolling to the end reads the rest', async ({ page }) => {
    const id = listTasks(mainProject).find((task) => task.taskStatus === 'doing' && task.assignee === 'ai')!.id;
    for (let n = 1; n <= 12; n += 1) cliOk(mainProject, askArgs(id, decisionJson(`Finished question ${n}`)));
    for (const question of messagesOf('question').filter((m) => m.body.includes('Finished question'))) {
      cliOk(mainProject, ['message', 'answer', question.id, '--choice', 'a', '--actor', 'human', '--via', 'cli']);
      cliOk(mainProject, ['message', 'accept', question.id, '--actor', 'ai']);
    }
    await readBoardAfterReset(page);
    await openMessageList(page);
    const list = messageList(page);
    await list.getByRole('tab', { name: /^AI's questions/ }).click();
    await expect(list.getByText('Finished question 12', { exact: true })).toBeVisible();
    // The end of the list in sight reads the next page; the last page ends the list.
    const end = list.getByTestId('message-list-end');
    await expect(async () => {
      await list.getByText(/^Finished question \d+$/).last().scrollIntoViewIfNeeded();
      await expect(end).toBeVisible({ timeout: 1000 });
    }).toPass();
    await expect(list.getByText('Finished question 1', { exact: true })).toBeVisible();
    await expect(list.getByText(/^Finished question \d+$/)).toHaveCount(12);
  });

  test('a closed question is removed from the list with its trash button, and its record stays', async ({ page }) => {
    const question = ask(13, 'Closed and set aside');
    cliOk(mainProject, ['message', 'withdraw', question, '--actor', 'ai']);
    await readBoardAfterReset(page);
    const list = await openMessageList(page);
    await list.getByRole('tab', { name: /^AI's questions/ }).click();
    await expect(list.getByText('Closed and set aside')).toBeVisible();

    await list.getByRole('button', { name: `Remove ${question} from the list` }).click();
    await expect(list.getByText('Closed and set aside')).toHaveCount(0);
    // Only the list forgets it: the record is still there.
    expect(messagesOf('question').find((message) => message.id === question)?.status).toBe('withdrawn');
  });

  test('a notice is listed with its mark, is not counted as unanswered, and Got it closes it', async ({ page }) => {
    // Without --kind, a message asked with --no-wait is a notice: the agent decided and went on.
    cliOk(mainProject, [
      'message', 'ask', '--actor', 'ai', '--task', '13', '--no-wait',
      '--questions-json', JSON.stringify({ questions: [{ body: 'I chose the faster plan.' }] }),
    ]);
    await readBoardAfterReset(page);
    // The fixture's #12 is the only question that waits for the person.
    await expect(band(page).getByRole('listitem').first()).toHaveText(/^AI's questions 1$/);

    const list = await openMessageList(page);
    await expect(list.getByText('Work continues without an answer')).toBeVisible();
    await list.getByRole('button', { name: /I chose the faster plan\./ }).click();
    await expect(answerDialog(page)).toContainText('I chose the faster plan.');
    await send(page);
    await expect
      .poll(() => messagesOf('question').find((message) => message.body.includes('I chose the faster plan.'))?.status)
      .not.toBe('open');
    // A notice stopped nothing: the card never waited.
    expect(show(13).awaitingAnswer).toBe(false);
  });
});
