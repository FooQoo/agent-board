import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { askArgs, cliOk, decisionJson, mainHome, mainProject, resetBoard, listTasks } from '../helpers/cli';
import { expect, test } from '../helpers/fixtures';
import { answerDialog, fillAnswer, listRow, messageBand, messageList, openAnswer, openMessageList, send } from '../helpers/answer';
import { readBoardAfterReset, waitForSync } from '../helpers/ui';

// The messages of the board: a request sent with Ask AI, a plan the AI proposed as drafts and a person starts,
// and the images that travel with a request.

const png = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgaPj/HwAEggJ/59habAAAAABJRU5ErkJggg==',
  'base64',
);

const lane = (page: import('@playwright/test').Page, name: string) => page.getByRole('region', { name });

type Listed = { id: string; body: string; status: string };

function messages(type: 'question' | 'request'): Listed[] {
  const out = cliOk(mainProject, ['message', 'ls', '--type', type, '--status', 'all', '--json']).stdout;
  return JSON.parse(out).messages;
}

test.use({ deviceScaleFactor: process.env.AB_SHOTS ? 2 : 1 });

test.beforeEach(async ({ page }) => {
  resetBoard(mainProject);
  await page.goto('/');
  await waitForSync(page);
  await readBoardAfterReset(page);
});

test('a request sent with Ask AI waits in the Messages band until it is picked up or withdrawn', async ({ page }) => {
  const band = messageBand(page);
  const mine = band.getByRole('listitem').filter({ hasText: /^Your requests/ });
  await expect(mine).toContainText('0');

  await page.getByRole('button', { name: 'Ask AI', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Ask AI' });
  const editor = dialog.getByRole('textbox', { name: 'What would you like done?' });
  await editor.fill('Add a reset link to the login page.');
  await dialog.getByRole('button', { name: 'Send request' }).click();
  await expect(dialog).toBeHidden();

  // It is a message, not a task. The open list covers the band, so the list below shows it waiting for an AI.
  const [request] = messages('request');
  expect(request).toMatchObject({ body: expect.stringContaining('Add a reset link to the login page.'), status: 'open' });
  expect(listTasks(mainProject).some((task) => task.title.includes('reset link'))).toBe(false);

  // Sending opens the Messages list on "Your requests", where the sent request is listed; its detail offers Withdraw.
  const list = messageList(page);
  await expect(list.getByRole('tab', { name: /^Your requests/ })).toHaveAttribute('aria-selected', 'true');
  if (process.env.AB_SHOTS) {
    await page.waitForTimeout(600);
    await page.screenshot({ path: `${process.env.AB_SHOTS}/pc-after-send.png` });
  }
  await expect(listRow(page, /^Request You → AI/)).toContainText('Waiting to be picked up');
  await listRow(page, /^Request You → AI/).click();
  await expect(answerDialog(page)).toContainText('Add a reset link to the login page.');
  await answerDialog(page).getByRole('button', { name: 'Withdraw' }).click();

  await expect(answerDialog(page).getByRole('tab', { name: /^Your requests/ })).toBeVisible();
  // A withdrawn request stays in the list as a closed one; the trash button asks first, then sets it aside, and the record stays.
  const closed = listRow(page, /^Request You → AI/);
  await expect(closed).toContainText('Closed');
  await expect(closed).not.toContainText('Waiting to be picked up');
  expect(messages('request')[0].status).toBe('withdrawn');
  await answerDialog(page).getByRole('button', { name: /^Remove Q-\d+ from the list$/ }).click();
  await expect(answerDialog(page)).toContainText('The request is removed from the list.');
  await answerDialog(page).getByRole('button', { name: 'Remove', exact: true }).click();
  await expect(listRow(page, /^Request You → AI/)).toHaveCount(0);
  expect(messages('request')[0].status).toBe('withdrawn');

  // It stays out of the list after the page is read again.
  await page.reload();
  await waitForSync(page);
  await openMessageList(page);
  await messageList(page).getByRole('tab', { name: /^Your requests/ }).click();
  await expect(listRow(page, /^Request You → AI/)).toHaveCount(0);
});

test('the latest ten finished questions are listed first, and scrolling to the end reads the rest', async ({ page }) => {
  const id = listTasks(mainProject).find((task) => task.taskStatus === 'doing' && task.assignee === 'ai')!.id;
  for (let n = 1; n <= 12; n += 1) cliOk(mainProject, askArgs(id, decisionJson(`Finished question ${n}`)));
  for (const question of messages('question').filter((m) => m.body.includes('Finished question'))) {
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

test('a count in the band opens the list on its own tab', async ({ page }) => {
  cliOk(mainProject, ['message', 'send', '--actor', 'human', `--text=Add a reset link to the login page.`]);
  await readBoardAfterReset(page);

  await messageBand(page).getByRole('button', { name: /^Your requests/ }).click();
  await expect(messageList(page).getByRole('tab', { name: /^Your requests/ })).toHaveAttribute('aria-selected', 'true');
  await page.keyboard.press('Escape');
  await expect(messageList(page)).toBeHidden();

  await messageBand(page).getByRole('button', { name: /^AI's questions/ }).click();
  await expect(messageList(page).getByRole('tab', { name: /^AI's questions/ })).toHaveAttribute('aria-selected', 'true');
});

test('the pictures sent with a request show in its detail from the message attachment route', async ({ page }) => {
  const picture = path.join(mainHome(), 'login.png');
  writeFileSync(picture, png);
  cliOk(mainProject, ['message', 'send', '--actor', 'human', `--text=The login page looks like this:\n\n![login](attachments/login.png)`, '--image', picture]);
  await readBoardAfterReset(page);

  const [request] = messages('request');
  await openMessageList(page);
  const list = page.getByRole('dialog', { name: 'Messages' });
  await list.getByRole('tab', { name: /^Your requests/ }).click();
  await listRow(page, /^Request You → AI/).click();

  const image = answerDialog(page).getByRole('img', { name: 'login' });
  await expect(image).toBeVisible();
  await expect(image).toHaveAttribute('src', new RegExp(`/messages/${request.id}/attachments/login\\.png$`));
  await expect.poll(() => image.evaluate((element) => (element as HTMLImageElement).naturalWidth)).toBeGreaterThan(0);
  await expect(answerDialog(page).getByRole('button', { name: 'Withdraw' })).toBeVisible();
});

test('a question ends its options with Other, and choosing it with a note answers from the card', async ({ page }) => {
  const id = listTasks(mainProject).find((task) => task.taskStatus === 'doing' && task.assignee === 'ai')!.id;
  cliOk(mainProject, askArgs(id, JSON.stringify({
    questions: [{ body: 'What should the page say?', choices: [{ id: 'hello', label: 'Hello' }, { id: 'bye', label: 'Goodbye' }] }],
  })));
  await readBoardAfterReset(page);
  const dialog = await openAnswer(page, id);
  // The board appends the reserved last option after the agent's own.
  const radios = dialog.getByRole('radio');
  await expect(radios).toHaveCount(3);
  await expect(radios.last()).toHaveAccessibleName('Other (write in the note)');
  await fillAnswer(dialog, { choice: 'Other (write in the note)', text: 'Say hello.' });
  await send(page);
  const asked = messages('question').find((question) => question.body.includes('What should the page say?'));
  expect(asked?.status).toBe('answered');
});
