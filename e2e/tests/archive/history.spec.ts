import { readFileSync } from 'node:fs';
import path from 'node:path';
import { cliOk, connectFixtureAgent, createEmptyProject, projectId, replaceFileAtomically, workspace } from '../../helpers/cli';
import { expect, test, type OwnServe, type Page } from '../../helpers/own-serve';
import { openHeaderItem, waitForSync } from '../../helpers/ui';

// The history of a card that finished by itself: the automatic Done is recorded once, and archiving and restoring the
// card add their own entries and keep what was there. Every test has a data area and a serve of its own
// (helpers/own-serve.ts) with one project in it.

const PROJECT = 'Archive History';
const AUTO_DONE = 'The final result was recorded and every planned result was delivered.';
const CONDITIONS =
  '---\nacceptance:\n  - id: AC-1\n    text: All work is complete\n    done: false\n---\n\nComplete this task.';

interface TaskView {
  taskStatus: string;
  archivedAt: string | null;
  history: { at: string; reason: string }[];
}

const details = (page: Page) => page.getByRole('complementary', { name: 'Task details' });

function setup(serve: OwnServe) {
  createEmptyProject(serve.home, PROJECT);
  const run = (args: string[]) => cliOk(PROJECT, args, serve.home).stdout;
  const show = (id: number): TaskView => (JSON.parse(run(['show', String(id), '--json'])) as { task: TaskView }).task;
  /** An AI card in Doing whose every condition is met by editing TASK.md; the card is Done once its final result is in. */
  const finishedCard = async (title: string): Promise<{ id: number; file: string }> => {
    const added = JSON.parse(run(['add', title, `--desc=${CONDITIONS}`, '--assignee', 'ai', '--actor', 'human', '--json'])) as { task: { id: number } };
    connectFixtureAgent(serve.home, PROJECT);
    const id = added.task.id;
    run(['mv', String(id), 'doing', '--actor', 'ai', '--reason', 'Start completed work']);
    const file = path.join(workspace(PROJECT, serve.home).folder, 'tasks', String(id), 'TASK.md');
    const original = readFileSync(file, 'utf8');
    const completed = original.replace('done: false', 'done: true');
    expect(completed).not.toBe(original);
    replaceFileAtomically(file, completed);
    // Checking the conditions alone does not finish the card: the final result does, with every condition met.
    run(['result', 'add', String(id), '--final', '--summary', 'All work is complete.', '--actor', 'ai']);
    await expect.poll(() => show(id).taskStatus).toBe('done');
    return { id, file };
  };
  return { run, show, finishedCard, path: `/?project=${projectId(PROJECT, serve.home)}` };
}

test('the automatic Done is recorded once, and rewriting TASK.md does not record it again', async ({ ownServe }) => {
  const { run, show, finishedCard } = setup(ownServe);
  const { id, file } = await finishedCard('Automatic completion history');
  const automaticDone = show(id).history.filter((event) => event.reason.includes(AUTO_DONE));
  expect(automaticDone).toHaveLength(1);
  const afterDone = show(id).history.length;

  replaceFileAtomically(file, readFileSync(file, 'utf8'));
  // The serve reads the rewritten file when it reloads the project. A card added afterwards is in the same or a later
  // reload, so once the serve lists it the rewrite has been read.
  const marker = JSON.parse(run(['add', 'Reload marker', '--desc=Marker.', '--assignee', 'human', '--actor', 'human', '--json'])) as { task: { id: number } };
  await expect
    .poll(async () => {
      const response = await fetch(`${ownServe.url}api/projects/${projectId(PROJECT, ownServe.home)}/summary`);
      return ((await response.json()) as { tasks: { id: number }[] }).tasks.some((card) => card.id === marker.task.id);
    })
    .toBe(true);
  expect(show(id).history).toHaveLength(afterDone);
});

test('archiving and restoring a finished card keep its history and add one entry each', async ({ page, ownServe }) => {
  const { show, finishedCard, path: boardPath } = setup(ownServe);
  const { id, file } = await finishedCard('Automatic completion history');
  await page.goto(boardPath);
  await waitForSync(page);

  await page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) }).click();
  const panel = details(page);
  await panel.getByRole('button', { name: 'Archive task' }).click();
  await panel.getByRole('group', { name: new RegExp(`Archive #${id}`) }).getByRole('button', { name: 'Archive', exact: true }).click();
  await openHeaderItem(page, 'Archive');
  await page.getByRole('button', { name: /Automatic completion history/ }).click();
  await panel.getByRole('tab', { name: /^History/ }).click();
  await expect(panel.getByRole('tabpanel')).toContainText('Archive');
  await expect(panel.getByRole('tabpanel')).toContainText(AUTO_DONE);
  await panel.getByRole('button', { name: 'Restore', exact: true }).click();
  await expect.poll(() => show(id).archivedAt).toBeNull();
  const task = show(id);
  expect(task.history.filter((event) => event.reason.includes('Archived'))).toHaveLength(1);
  expect(task.history.filter((event) => event.reason.includes('Restored'))).toHaveLength(1);
  expect(task.history.filter((event) => event.reason.includes(AUTO_DONE))).toHaveLength(1);
  expect(readFileSync(file, 'utf8')).toContain('Restored');
});
