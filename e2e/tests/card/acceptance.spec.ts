import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { card } from '../../helpers/board-ui';
import { cli, cliOk, mainProject, nextTaskId, projectId, replaceFileAtomically, resetBoard, workspace, type TaskJson } from '../../helpers/cli';
import { putDraft } from '../../helpers/drafts';
import { expect, test, type Locator, type Page } from '../../helpers/fixtures';
import { waitForSync } from '../../helpers/ui';

// The acceptance conditions on the real page and in the real CLI: how they show on the board and in the details,
// how a person edits and checks them, what a broken frontmatter does, and when an agent may not move a card to Done.
// Every test makes the card it needs, so it does not depend on the seed's card numbers.

interface Condition {
  id: string;
  text: string;
  done: boolean;
}

interface Shown extends TaskJson {
  description: string;
  draft: 'human' | 'ai' | null;
  acceptance: Condition[];
  acceptanceError: boolean;
}

const details = (page: Page) => page.getByRole('complementary', { name: 'Task details' });
const task = (page: Page, id: number) => page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });

function show(id: number): Shown {
  return JSON.parse(cliOk(mainProject, ['show', String(id), '--json']).stdout).task;
}

/** The TASK.md file of a card in the shared folder. */
function taskFile(id: number): string {
  return path.join(workspace(mainProject).folder, 'tasks', String(id), 'TASK.md');
}

/** A card the CLI writes with the given frontmatter and body; returns its ID. */
function addTask(title: string, description: string, assignee: 'ai' | 'human' = 'ai'): number {
  const id = nextTaskId(mainProject);
  // An AI card in Todo needs a condition, so a card meant to have none is a person's card.
  cliOk(mainProject, ['add', title, `--desc=${description}`, '--assignee', assignee]);
  return id;
}

/** The frontmatter and body of a card with the given conditions, written the way an agent writes them. */
function frontmatter(conditions: Condition[], body = 'Body text.'): string {
  const items = conditions.map((c) => `  - id: ${c.id}\n    text: ${c.text}\n    done: ${c.done}`).join('\n');
  return `---\nacceptance:\n${items}\n---\n\n${body}\n`;
}

const THREE: Condition[] = [
  { id: 'AC-1', text: 'The list is returned as JSON', done: false },
  { id: 'AC-2', text: 'Deletion asks for confirmation', done: false },
  { id: 'AC-3', text: 'The page is readable on a phone', done: false },
];

/** Reset the board, make one card with `description`, and open the page on it. */
async function openWith(page: Page, title: string, description: string, assignee: 'ai' | 'human' = 'ai'): Promise<number> {
  resetBoard(mainProject);
  const id = addTask(title, description, assignee);
  await page.goto('/');
  await waitForSync(page);
  await expect(task(page, id)).toBeVisible();
  return id;
}

/** Make a card a draft so that a person can edit it on the page. */
async function startFromDraft(page: Page, id: number): Promise<void> {
  await task(page, id).click();
  await putDraft(id);
  await expect.poll(() => show(id).draft).toBe('human');
}

/** Open the card's edit dialog and wait until its text has loaded. */
async function openEdit(page: Page, id: number): Promise<{ dialog: Locator; editor: Locator }> {
  await task(page, id).click();
  await details(page).getByRole('button', { name: 'Open full screen (task)', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: new RegExp(`^#${id} Task preview`) });
  await expect(dialog).toBeVisible();
  const editor = dialog.getByRole('textbox', { name: 'Description (Markdown)' });
  await expect(editor.getByText(/./).first()).toBeVisible();
  return { dialog, editor };
}

test('the board and the details show the number of conditions done, and nothing for a task without conditions', async ({ page }) => {
  resetBoard(mainProject);
  const none = addTask('No conditions', frontmatter([], 'Only a body.'), 'human');
  const partial = addTask('Partly done', frontmatter([{ id: 'AC-1', text: 'First', done: true }, { id: 'AC-2', text: 'Second', done: false }]));
  const complete = addTask('All done', frontmatter([{ id: 'AC-1', text: 'First', done: true }, { id: 'AC-2', text: 'Second', done: true }]));
  await page.goto('/');
  await waitForSync(page);

  // The number sits in the card's name, after the owner: "#N AI 1/2 Partly done ...".
  await expect(task(page, none)).toHaveAccessibleName(new RegExp(`^#${none} User No conditions \\d\\d/\\d\\d`));
  await expect(task(page, partial)).toHaveAccessibleName(new RegExp(`^#${partial} AI 1/2 Partly done `));
  await expect(task(page, complete)).toHaveAccessibleName(new RegExp(`^#${complete} AI 2/2 All done `));

  // Conditions have their own tab.
  await task(page, partial).click();
  await details(page).getByRole('tab', { name: 'Conditions', exact: true }).click();
  await expect(details(page).getByRole('tabpanel')).toContainText('1 / 2');
  await expect(details(page).getByText('First', { exact: true })).toBeVisible();
  await expect(details(page).getByText('Second', { exact: true })).toBeVisible();
});

test('a person edits the conditions of a draft: removes, adds without reusing a number, checks, and saves them together with the body', async ({ page }) => {
  const id = await openWith(page, 'Edit me', frontmatter(THREE, 'Old text.'));
  await startFromDraft(page, id);

  const { dialog } = await openEdit(page, id);
  await dialog.getByRole('button', { name: /^Acceptance conditions/ }).click();
  await dialog.getByRole('button', { name: 'Remove AC-2' }).click();
  await dialog.getByRole('button', { name: 'Add condition' }).click();
  await dialog.getByRole('textbox', { name: 'Condition AC-4' }).fill('The fourth condition');
  await dialog.getByRole('checkbox', { name: 'Done: AC-1' }).check();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toHaveCount(0);

  // After Save the conditions are in the order shown, and the body is kept.
  await expect
    .poll(() => show(id).acceptance)
    .toEqual([
      { id: 'AC-1', text: THREE[0].text, done: true },
      { id: 'AC-3', text: THREE[2].text, done: false },
      { id: 'AC-4', text: 'The fourth condition', done: false },
    ]);
  expect(show(id).description).toContain('Old text.');
});

test('cancelling the edit dialog discards the changes to the conditions', async ({ page }) => {
  const id = await openWith(page, 'Cancel me', frontmatter(THREE));
  await startFromDraft(page, id);

  const { dialog } = await openEdit(page, id);
  await dialog.getByRole('button', { name: /^Acceptance conditions/ }).click();
  await dialog.getByRole('button', { name: 'Remove AC-1' }).click();
  await dialog.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(dialog).toHaveCount(0);
  expect(show(id).acceptance).toEqual(THREE);
});

test('a save of the body keeps the other frontmatter keys, which the page does not show', async ({ page }) => {
  const id = await openWith(page, 'Keep my keys', '---\ntags:\n  - plan\nacceptance: []\n---\n\nold\n', 'human');
  await startFromDraft(page, id);

  const { dialog, editor } = await openEdit(page, id);
  await editor.getByText('old').click();
  await page.keyboard.press('End');
  await page.keyboard.type(' more');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toHaveCount(0);

  await expect.poll(() => readFileSync(taskFile(id), 'utf8')).toContain('old more');
  expect(readFileSync(taskFile(id), 'utf8')).toContain('tags:');
  expect(show(id).acceptance).toEqual([]);
});

test('a frontmatter that cannot be read is shown as a problem, the body stays visible, and the task reads unreadable until the file is fixed', async ({ page }) => {
  resetBoard(mainProject);
  const id = addTask('Broken', frontmatter(THREE, 'Body stays visible.'));
  const original = readFileSync(taskFile(id), 'utf8');
  const broken = original.replace('done: false', 'done: maybe');
  writeFileSync(taskFile(id), broken, 'utf8');
  await page.goto('/');
  await waitForSync(page);

  await expect(task(page, id).getByRole('status').filter({ hasText: 'Unreadable' })).toBeVisible();
  await task(page, id).click();
  await expect(details(page).getByText('Body stays visible.')).toBeVisible();
  await expect(details(page).getByRole('status').filter({ hasText: 'Acceptance conditions cannot be read' })).toContainText(`tasks/${id}/TASK.md`);

  // The product does not rewrite the file; the CLI reports the same problem.
  expect(readFileSync(taskFile(id), 'utf8')).toBe(broken);
  const snapshot = JSON.parse(cliOk(mainProject, ['snapshot', '--json']).stdout);
  expect(snapshot.problems).toEqual(expect.arrayContaining([expect.objectContaining({ file: expect.stringContaining(`tasks/${id}/TASK.md`) })]));

  // Fixing the file brings the progress back.
  replaceFileAtomically(taskFile(id), original);
  await expect(task(page, id)).toHaveAccessibleName(new RegExp(`^#${id} AI 0/3 Broken `), { timeout: 15_000 });
});

test('an agent cannot move a task to Done while a condition is unmet, and a person can', async ({ page }) => {
  const id = await openWith(page, 'Unmet', frontmatter([{ id: 'AC-1', text: 'Still open', done: false }]));
  const refused = cli(mainProject, ['mv', String(id), 'done', '--actor', 'ai', '--reason', 'Finished.']);
  expect(refused.code).toBe(2);
  expect(refused.stderr).toContain('unmet acceptance conditions: AC-1');
  expect(show(id).taskStatus).toBe('todo');

  // A person moves the card from the page, with the conditions still unmet.
  const moved = await page.evaluate(
    async ({ url, body }) => {
      const meta = document.querySelector('meta[name="agboard-token"]')?.getAttribute('content') ?? '';
      const response = await fetch(url, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', 'X-Agboard-Token': meta },
        body: JSON.stringify(body),
      });
      return response.status;
    },
    { url: `/api/projects/${projectId(mainProject)}/tasks/${id}/move`, body: { taskStatus: 'done', reason: 'Dropped the condition.' } },
  );
  expect(moved).toBe(200);
  expect(show(id).taskStatus).toBe('done');
  await expect(card(page, 'Done', id)).toBeVisible();
});

test('a person checks and unchecks a condition in the details, and the history names the change', async ({ page }) => {
  const conditions = Array.from({ length: 24 }, (_, index) => ({ id: `AC-${index + 1}`, text: `Task check ${index + 1}`, done: index === 0 }));
  const id = await openWith(page, 'Conditions detail', frontmatter(conditions, 'Task body.'), 'human');
  await task(page, id).click();
  await details(page).getByRole('tab', { name: 'Conditions', exact: true }).click();
  const panel = details(page).getByRole('tabpanel');
  await expect(panel.getByRole('checkbox')).toHaveCount(24);
  const done = () => show(id).acceptance.map((item) => item.done);
  // AC-1 starts checked and AC-2 unchecked.
  const second = panel.getByRole('checkbox', { name: 'Task check 2', exact: true });
  await second.check();
  await expect(second).toBeChecked();
  await expect.poll(() => done().slice(0, 2)).toEqual([true, true]);
  await panel.getByRole('checkbox', { name: 'Task check 1', exact: true }).uncheck();
  await expect.poll(() => done().slice(0, 2)).toEqual([false, true]);
  await expect(panel.getByRole('alert')).toHaveCount(0);
  // The history names the person's change.
  await details(page).getByRole('tab', { name: /^History/ }).click();
  await expect(details(page).getByRole('tabpanel')).toContainText('A person marked AC-1 as not met.');
});
