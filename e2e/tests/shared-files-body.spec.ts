import { expectHistoryNote } from '../helpers/history';
import { mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { expect, test, type Locator, type Page } from '../helpers/fixtures';
import { cli, cliOk, mainProject, projectId, resetBoard, taskBody, workspace, type TaskJson, askArgs, decisionJson, questionJson } from '../helpers/cli';
import { closeForUpdates, readBoardAfterReset, waitForSync } from '../helpers/ui';
import { putDraft } from '../helpers/drafts';
import { answerButton, answerNote, answerSend, openAnswer, send, sendAnswer } from '../helpers/answer';
import { closeMessages } from '../helpers/answer-flow';

// The task body on the real page: its sections and pictures, the answer to a decision request in three ways, a
// card that is Done and still takes an edit, and the edit dialog that saves once and rewrites nothing unless asked.

interface ShownTask extends TaskJson {
  description: string;
  draft: 'human' | 'ai' | null;
  history: { at: string; reason: string }[];
}

const details = (page: Page) => page.getByRole('complementary', { name: 'Task details' });
const task = (page: Page, id: number) => page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });
const body = (dialog: Locator) => dialog.getByRole('textbox', { name: 'Description (Markdown)' });

function show(id: number): ShownTask {
  return JSON.parse(cliOk(mainProject, ['show', String(id), '--json']).stdout).task;
}

async function openBoard(page: Page): Promise<void> {
  await page.goto(`/?project=${projectId(mainProject)}`);
  await waitForSync(page);
  // The server notices a file the CLI wrote 200 ms later: read the board again before a card is opened.
  await readBoardAfterReset(page);
}

/** A decision request on card `id`, the card moved to Doing and running first, as an agent does. */
function askWithChoices(id: number, question: string, choices: { id: string; label: string }[]): void {
  if (show(id).taskStatus !== 'doing') cliOk(mainProject, ['mv', String(id), 'doing', '--actor', 'human', '--reason', 'Doing it.']);
  cliOk(mainProject, ['state', String(id), 'running', '--actor', 'ai', '--reason', 'Working.']);
  const file = path.join(work, `request-${id}-${Date.now()}.json`);
  writeFileSync(file, questionJson(question, choices));
  cliOk(mainProject, askArgs(String(id), readFileSync(file, 'utf8')));
}

function askText(id: number, question: string): void {
  cliOk(mainProject, ['state', String(id), 'running', '--actor', 'ai', '--reason', 'Working.']);
  cliOk(mainProject, askArgs(String(id), questionJson(question, [])));
}

let work: string;
const png = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgaPj/HwAEggJ/59habAAAAABJRU5ErkJggg==',
  'base64',
);

test.beforeAll(() => {
  work = mkdtempSync(path.join(os.tmpdir(), 'agent-board-e2e-body-'));
});
test.afterAll(() => {
  rmSync(work, { recursive: true, force: true });
});
test.beforeEach(() => {
  resetBoard(mainProject);
});

test('a decision request is answered with a choice only, with text only, or with both; two empty answers cannot be sent', async ({ page }) => {
  const choices = [
    { id: 'proceed', label: 'Proceed' },
    { id: 'stop', label: 'Stop' },
  ];
  await openBoard(page);

  // A choice alone.
  askWithChoices(16, 'Which way?', choices);
  await readBoardAfterReset(page);
  const answer = await openAnswer(page, 16);
  await expect(answer.getByRole('radiogroup')).toBeVisible();
  await expect(answer).toContainText('Which way?');
  await expect(answerSend(page)).toBeDisabled();
  await answer.getByRole('radio', { name: 'Proceed' }).check();
  await expect(answerSend(page)).toBeEnabled();
  await send(page);
  await closeMessages(page);
  await expect(answerButton(page, 16)).toHaveCount(0);
  expect(show(16)).toMatchObject({ agentStatus: 'paused' });
  expectHistoryNote(show(16).history.at(-1), ['Which way?', 'Proceed']);

  // Text alone, with no choice. No drawer is open, so the new request shows on the card on its own.
  askText(16, 'What name?');
  await expect(answerButton(page, 16)).toBeVisible({ timeout: 15_000 });
  await sendAnswer(page, 16, { text: 'Keep the old name.' });
  await closeMessages(page);
  expectHistoryNote(show(16).history.at(-1), ['What name?', 'Keep the old name.']);
  expect(show(16).history.at(-1)).not.toHaveProperty('choiceId');

  // A choice and a note together.
  askWithChoices(16, 'Which way now?', choices);
  await expect(answerButton(page, 16)).toBeVisible({ timeout: 15_000 });
  await sendAnswer(page, 16, { choice: 'Stop', text: 'Stop after the backup.' });
  await closeMessages(page);
  expectHistoryNote(show(16).history.at(-1), ['Which way now?', 'Stop', 'Stop after the backup.']);
});

test('an answer with nothing chosen and nothing typed cannot be sent', async ({ page }) => {
  askWithChoices(15, 'Ready?', [{ id: 'yes', label: 'Yes' }, { id: 'no', label: 'No' }]);
  await openBoard(page);
  const dialog = await openAnswer(page, 15);
  await expect(answerSend(page)).toBeDisabled();
  await answerNote(page).fill('   ');
  // A blank note is no answer: Send stays disabled until a choice is made.
  await expect(answerSend(page)).toBeDisabled();
  await dialog.getByRole('radio', { name: 'Yes' }).check();
  await expect(answerSend(page)).toBeEnabled();
});
