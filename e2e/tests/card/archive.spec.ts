import { rmSync } from 'node:fs';
import path from 'node:path';
import { cliOk, listTasks, mainProject, nextTaskId, resetBoard, workspace } from '../../helpers/cli';
import { expect, test, type Page } from '../../helpers/fixtures';
import { waitForSync } from '../../helpers/ui';

// Archiving a card from its details, and a card that disappears from the files while it is selected. The test makes
// its own card, so it does not depend on the seed's numbering; IDs are never reused, so it takes the next one.
async function openWithDisposable(page: Page): Promise<{ id: number; ask: string }> {
  resetBoard(mainProject);
  const id = nextTaskId(mainProject);
  cliOk(mainProject, ['add', 'Disposable task', '--desc=Delete me']);
  await page.goto('/');
  await waitForSync(page);
  await expect(task(page, id)).toBeVisible();
  return { id, ask: `Archive #${id} "Disposable task"? You can restore it from the archive.` };
}

const panel = (page: Page) => page.getByRole('complementary', { name: 'Task details' });
const task = (page: Page, id: number) => page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });

test('Cancel closes the archive confirmation and keeps the task', async ({ page }) => {
  const { id, ask } = await openWithDisposable(page);
  await task(page, id).click();
  await panel(page).getByRole('button', { name: 'Archive task' }).click();

  const confirm = panel(page).getByRole('group', { name: ask });
  await expect(confirm).toBeVisible();
  await expect(confirm).toContainText(ask);
  await expect(confirm.getByRole('button', { name: 'Archive', exact: true })).toBeVisible();

  await confirm.getByRole('button', { name: 'Cancel' }).click();
  await expect(confirm).toHaveCount(0);
  await expect(panel(page).getByRole('heading', { level: 2 })).toHaveText('Disposable task');
  await expect(task(page, id)).toBeVisible();
  expect(listTasks(mainProject).map((c) => c.id)).toContain(id);
});

test('archive removes the task from the board and clears the selection, and the numbering goes on', async ({ page }) => {
  const { id } = await openWithDisposable(page);
  await task(page, id).click();
  await panel(page).getByRole('button', { name: 'Archive task' }).click();
  await panel(page).getByRole('button', { name: 'Archive', exact: true }).click();

  await expect(panel(page)).toContainText('Select a task to see its details.');
  await expect(task(page, id)).toHaveCount(0);
  await expect(page.getByRole('contentinfo')).toContainText('8 tasks');
  expect(listTasks(mainProject).map((c) => c.id)).not.toContain(id);
  // IDs are never reused.
  expect(JSON.parse(cliOk(mainProject, ['add', 'Next', '--json']).stdout).task.id).toBe(id + 1);
});

test('a task whose folder is removed while it is selected clears the selection', async ({ page }) => {
  const { id } = await openWithDisposable(page);
  await task(page, id).click();
  await expect(panel(page).getByRole('heading', { level: 2 })).toHaveText('Disposable task');

  // The deletion command asks a person at a terminal, so the card is removed the way an editor would: its folder goes.
  rmSync(path.join(workspace(mainProject).folder, 'tasks', String(id)), { recursive: true, force: true });

  // The deletion reaches the page, and the selection is cleared.
  await expect(task(page, id)).toHaveCount(0, { timeout: 15_000 });
  await expect(panel(page)).toContainText('Select a task to see its details.');
  await expect(page.getByRole('contentinfo')).toContainText('8 tasks');
});
