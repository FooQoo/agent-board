import { writeFileSync } from 'node:fs';
import {
  answerButton,
  answerDialog,
  answerSend,
  askItem,
  fillAnswer,
  messageBand,
  openAnswer,
  openMessageList,
  openQuestionCount,
  phoneBar,
  send,
} from '../../helpers/answer';
import { closeMessages } from '../../helpers/answer-flow';
import { askArgs, cli, cliOk, decisionJson, mainProject } from '../../helpers/cli';
import { expect, test } from '../../helpers/remote';

// Answering and reading cards from the phone through the entrance: the answer reaches the shared files, the bottom bar
// counts the open questions, and the images of a question and of a history note come through the board's attachment
// route. Each test has an entrance and a data area of its own with the sample board: #12 waits on a question, #13 is
// idle in Doing, #15 is an AI card in Todo.
test.use({ viewport: { width: 375, height: 812 }, locale: 'en-US', timezoneId: 'UTC' });

/** A one-pixel PNG, written to a file the CLI can attach. */
function picture(path: string): string {
  writeFileSync(
    path,
    Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgaPj/HwAEggJ/59habAAAAABJRU5ErkJggg==', 'base64'),
  );
  return path;
}

const json = (home: string, args: string[]) => JSON.parse(cliOk(mainProject, [...args, '--json'], home).stdout);

// The phone answers from the bottom sheet; the card itself carries only the button.
test('the phone answers a question from the sheet, and the answer reaches the shared files', async ({ page, remote }) => {
  const entrance = await remote.start();
  await entrance.open(page, remote.phoneUrl(entrance));
  // The phone shows one lane at a time, and opens on Doing, where the card waiting for an answer is.
  const article = page.getByRole('article', { name: /Restore a board from JSON/ });
  // The card shows the button only: no question, no choices, no note.
  await expect(article.getByRole('button', { name: 'Answer the question' })).toBeVisible();
  await expect(article.getByRole('textbox')).toHaveCount(0);

  const sheet = await openAnswer(page, 12);
  await expect(sheet.getByText('Waiting for confirmation on how to replace a board.')).toBeVisible();
  // One question, one button: Send answer stays disabled until an option is chosen.
  await expect(answerSend(page)).toBeDisabled();
  await expect(sheet.getByRole('button', { name: 'Send all', exact: true })).toHaveCount(0);
  await expect(sheet.getByRole('button', { name: 'Review and send', exact: true })).toHaveCount(0);

  // Closing without sending (Later) keeps the question open.
  await sheet.getByRole('button', { name: 'Later' }).click();
  await closeMessages(page);
  await expect(article.getByRole('button', { name: 'Answer the question' })).toBeVisible();

  await openAnswer(page, 12);
  await fillAnswer(answerDialog(page), { choice: 'Keep compatibility (recommended)', text: 'Reviewed on the phone.' });
  const answered = page.waitForResponse((response) =>
    response.url().includes('/messages/answers') && response.request().method() === 'POST');
  await send(page);
  expect((await answered).status()).toBe(200);
  await closeMessages(page);
  await expect(article.getByRole('button', { name: 'Answer the question' })).toHaveCount(0);

  const task = json(remote.home, ['show', '12']).task as {
    agentStatus: string;
    pendingRequestId: string | null;
    history: { reason: string }[];
  };
  expect(task.pendingRequestId).toBeNull();
  // The sample card was paused on its question; the answer does not start it again.
  expect(task.agentStatus).toBe('paused');
  expect(task.history.at(-1)?.reason).toContain('Reviewed on the phone.');
});

test('the phone bar counts the open questions; a question picked in its list is answered from the sheet', async ({ page, remote }) => {
  const entrance = await remote.start();
  await entrance.open(page, remote.phoneUrl(entrance));
  // The bottom bar is always there, and Messages carries the number of open questions.
  await expect(phoneBar(page)).toBeVisible();
  await expect(messageBand(page)).toHaveCount(0);
  const countOf = () => openQuestionCount(page);
  await expect.poll(countOf).not.toBeNaN();
  const before = await countOf();
  // Ask sits in the middle of the bar.
  await expect(askItem(page)).toBeVisible();

  const asked = cli(mainProject, askArgs('13', decisionJson('Which plan for the band?')), remote.home);
  expect(asked.code, asked.stderr).toBe(0);
  await expect.poll(countOf).toBe(before + 1);

  // The list's row opens the sheet at its question; Back to list returns to the list with the question still open.
  const list = await openMessageList(page);
  await list.getByRole('button', { name: /Which plan for the band\?/ }).click();
  const sheet = answerDialog(page);
  await sheet.getByRole('radio', { name: 'Plan B' }).click();
  await sheet.getByRole('button', { name: 'Back to list' }).click();
  await closeMessages(page);
  expect(json(remote.home, ['show', '13']).task.awaitingAnswer).toBe(true);

  await openMessageList(page);
  await answerDialog(page).getByRole('button', { name: /Which plan for the band\?/ }).click();
  await fillAnswer(answerDialog(page), { choice: 'Plan B' });
  await send(page);
  await closeMessages(page);
  await expect.poll(countOf).toBe(before);
  const stored = json(remote.home, ['show', '13']).task as { agentStatus: string; history: { reason: string }[] };
  expect(stored.agentStatus).toBe('idle');
  expect(stored.history.at(-1)?.reason).toContain('Plan B');
});

test('an image attached to the task shows in the sheet from the attachment route of the board', async ({ page, remote }, testInfo) => {
  const file = picture(testInfo.outputPath('question.png'));
  const attachment: string = json(remote.home, ['attachment', 'add', '13', '--file', file, '--actor', 'ai']).attachment.id;
  const asked = cli(mainProject, askArgs('13', decisionJson(`Which one?\n\n![the picture](attachment:${attachment})`)), remote.home);
  expect(asked.code, asked.stderr).toBe(0);

  const entrance = await remote.start();
  await entrance.open(page, remote.phoneUrl(entrance));
  await expect(answerButton(page, 13)).toBeVisible();
  await answerButton(page, 13).click();
  const sheet = answerDialog(page);
  const image = sheet.getByRole('img', { name: 'the picture' });
  await expect(image).toBeVisible();
  await expect(image).toHaveAttribute('src', new RegExp(`/api/projects/${remote.project}/tasks/13/attachments/${attachment}$`));
  await expect.poll(() => image.evaluate((img: HTMLImageElement) => img.complete && img.naturalWidth > 0)).toBe(true);
});

test('an image in a history reason shows in the History tab from the attachment route of the board', async ({ page, remote }, testInfo) => {
  const file = picture(testInfo.outputPath('evidence.png'));
  const added = json(remote.home, ['attachment', 'add', '15', '--file', file, '--actor', 'ai']);
  const reason = `Checked.\n\n| Screen | Result |\n| --- | --- |\n| Board | Passed |\n\n![the evidence](${added.path})`;
  const noted = cli(mainProject, ['history', 'add', '15', `--reason=${reason}`], remote.home);
  expect(noted.code, noted.stderr).toBe(0);

  const entrance = await remote.start();
  await entrance.open(page, remote.phoneUrl(entrance));
  // The phone board opens on Doing; the card is in Todo.
  await page.getByRole('tab', { name: /^Todo/ }).click();
  await page.getByRole('button', { name: 'Write the setup guide' }).click();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('tab', { name: /History/ }).click();
  await expect(dialog.getByRole('cell', { name: 'Passed' })).toBeVisible();
  const image = dialog.getByRole('img', { name: 'the evidence' });
  await expect(image).toBeVisible();
  await expect(image).toHaveAttribute('src', new RegExp(`/api/projects/${remote.project}/tasks/15/attachments/${added.attachment.id}$`));
  await expect.poll(() => image.evaluate((img: HTMLImageElement) => img.complete && img.naturalWidth > 0)).toBe(true);
});
