import { readFileSync } from 'node:fs';
import path from 'node:path';
import { answerDialog, fillAnswer, pressSend } from '../../helpers/answer';
import { closeMessages } from '../../helpers/answer-flow';
import { askArgs, cli, cliOk, connectFixtureAgent, createEmptyProject, defaultAcceptanceBody, projectId, workspace } from '../../helpers/cli';
import { expect, test } from '../../helpers/own-serve';

// A question answered in the phone's sheet: the answer reaches TASK.md and the history, the question's record says
// the screen gave it, and a second answer later from the CLI is refused. The test has a data area and a serve of its
// own (helpers/own-serve.ts).
test.use({ viewport: { width: 375, height: 812 }, hasTouch: true });

const PROJECT = 'Phone Answer Record';

test('an answer from the phone sheet updates TASK.md and the history, and a late CLI answer is refused', async ({ page, ownServe }) => {
  const home = ownServe.home;
  createEmptyProject(home, PROJECT);
  const run = (args: string[]) => cliOk(PROJECT, args, home).stdout;
  const added = JSON.parse(run(['add', 'Pending history answer', `--desc=${defaultAcceptanceBody}History body.`, '--assignee', 'ai', '--actor', 'human', '--json'])) as { task: { id: number } };
  connectFixtureAgent(home, PROJECT);
  const id = added.task.id;
  run(['mv', String(id), 'doing', '--actor', 'ai', '--reason', 'Begin review']);
  const question = { body: 'Which release should ship?', choices: [{ id: 'a', label: 'Plan A' }, { id: 'b', label: 'Plan B' }] };
  run([...askArgs(String(id), JSON.stringify({ questions: [question] })), '--json']);
  const requestId = (JSON.parse(run(['show', String(id), '--json'])) as { task: { pendingRequestId: string | null } }).task.pendingRequestId;
  expect(requestId).toBeTruthy();

  await page.goto(`/?project=${projectId(PROJECT, home)}`);
  // The phone shows one lane at a time; the task is in Doing.
  await page.getByRole('tab', { name: /^Doing / }).click();
  const article = page.getByRole('article', { name: /Pending history answer/ });
  // The card holds only the button; the answer is given in the sheet.
  await article.getByRole('button', { name: 'Answer the question' }).click();
  const sheet = answerDialog(page);
  await expect(sheet.getByText('Which release should ship?')).toBeVisible();
  await fillAnswer(sheet, { choice: 'Plan B', text: 'Ship the stable release.' });
  const answered = page.waitForResponse((response) => response.url().includes('/messages/answers') && response.request().method() === 'POST');
  await pressSend(page);
  expect((await answered).status()).toBe(200);
  await closeMessages(page);
  await expect(article.getByRole('button', { name: 'Answer the question' })).toHaveCount(0);

  const task = (JSON.parse(run(['show', String(id), '--json'])) as { task: { agentStatus: string; history: { reason: string }[] } }).task;
  expect(task.agentStatus).toBe('idle');
  expect(task.history.at(-1)?.reason).toContain('Ship the stable release.');
  expect(task.history.at(-1)?.reason).toContain('Plan B');
  const recorded = JSON.parse(run(['message', 'show', requestId!, '--json'])) as { question: { reply: unknown } };
  expect(recorded.question.reply).toMatchObject({ via: 'ui', choiceId: 'b', choiceLabel: 'Plan B', text: 'Ship the stable release.' });
  expect(readFileSync(path.join(workspace(PROJECT, home).folder, 'tasks', String(id), 'TASK.md'), 'utf8')).toContain('Ship the stable release.');
  expect(cli(PROJECT, ['message', 'answer', requestId!, '--actor', 'human', '--via', 'cli', '--text=Late answer', '--json'], home).code).not.toBe(0);
});
