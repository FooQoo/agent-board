import { writeFileSync } from 'node:fs';
import { cli, cliOk, listTasks, mainProject, nextTaskId, resetBoard } from '../../helpers/cli';
import { lane } from '../../helpers/board-ui';
import { archiveTask } from '../../helpers/drafts';
import { expect, test, type Page, type TestInfo } from '../../helpers/fixtures';
import { openHeaderItem, waitForSync } from '../../helpers/ui';

// The archive from the card's details to the archive screen and back: archiving keeps the body, images, and history,
// restoring returns the card to its lane, and an archived card can be deleted for good. Each test makes its own Done
// card on the reset board and, where it needs one already archived, archives it through the server first.

const png = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgaPj/HwAEggJ/59habAAAAABJRU5ErkJggg==',
  'base64',
);

const details = (page: Page) => page.getByRole('complementary', { name: 'Task details' });
const archivedRow = (page: Page, title: string) => page.getByRole('button', { name: new RegExp(title) });

test.beforeEach(() => {
  resetBoard(mainProject);
});

/** A card in Done. `image` adds one picture to it. A person's move passes over its open condition. */
function doneCard(title: string, testInfo: TestInfo, options: { description?: string; image?: boolean } = {}): number {
  const id = nextTaskId(mainProject);
  cliOk(mainProject, ['add', title, ...(options.description ? [`--desc=${options.description}`] : []), '--assignee', 'ai', '--actor', 'human']);
  if (options.image) {
    const file = testInfo.outputPath('archive-attachment.png');
    writeFileSync(file, png);
    cliOk(mainProject, ['attachment', 'add', String(id), '--file', file, '--actor', 'ai']);
  }
  cliOk(mainProject, ['mv', String(id), 'done', '--actor', 'human', '--reason', 'Prepare the archive test']);
  return id;
}

async function openBoard(page: Page): Promise<void> {
  await page.goto('/');
  await waitForSync(page);
}

async function openArchive(page: Page): Promise<void> {
  await openHeaderItem(page, 'Archive');
}

test('archiving a Done card removes it from the board, and the archive keeps its body, picture, and history', async ({ page }, testInfo) => {
  const title = 'Archive flow keep with attachment';
  const id = doneCard(title, testInfo, { description: 'Preserve this **Markdown** description through archive and restore.', image: true });
  await openBoard(page);

  const done = lane(page, 'Done');
  await done.getByRole('button', { name: new RegExp(title) }).click();
  await details(page).getByRole('button', { name: 'Archive task' }).click();
  await details(page).getByRole('button', { name: 'Archive', exact: true }).click();
  await expect(done.getByRole('button', { name: new RegExp(title) })).toHaveCount(0);
  await expect.poll(() => listTasks(mainProject).some((task) => task.id === id)).toBe(false);

  await openArchive(page);
  await archivedRow(page, title).click();
  await expect(details(page).getByRole('tabpanel')).toContainText('Preserve this Markdown description through archive and restore.');
  await expect(details(page).getByRole('region', { name: 'Image attachments' }).getByRole('button', { name: 'Preview archive-attachment.png' })).toHaveCount(1);
  await details(page).getByRole('tab', { name: /^History/ }).click();
  await expect(details(page).getByRole('tabpanel')).toContainText('Archive');
});

test('restoring an archived card returns it to Done, idle, with its title', async ({ page }, testInfo) => {
  const title = 'Archive flow restore';
  const id = doneCard(title, testInfo);
  await archiveTask(id);
  await openBoard(page);
  await expect(lane(page, 'Done').getByRole('button', { name: new RegExp(title) })).toHaveCount(0);

  await openArchive(page);
  await archivedRow(page, title).click();
  await details(page).getByRole('button', { name: 'Restore', exact: true }).click();
  await expect.poll(() => listTasks(mainProject).find((task) => task.id === id)?.taskStatus).toBe('done');
  expect(listTasks(mainProject).find((task) => task.id === id)).toMatchObject({ title, taskStatus: 'done', agentStatus: 'idle' });

  await page.getByRole('button', { name: 'Back to board' }).click();
  await expect(lane(page, 'Done').getByRole('button', { name: new RegExp(title) })).toBeVisible();
});

test('an archived card can be deleted for good, and Cancel keeps it', async ({ page }, testInfo) => {
  const title = 'Archive flow permanent delete';
  const id = doneCard(title, testInfo);
  await archiveTask(id);
  await openBoard(page);
  await openArchive(page);
  await archivedRow(page, title).click();

  await details(page).getByRole('button', { name: 'Delete task' }).click();
  await expect(details(page).getByText(`Delete #${id} "${title}" and its description, images, and history? This cannot be undone.`)).toBeVisible();
  await details(page).getByRole('button', { name: 'Cancel' }).click();
  await expect(archivedRow(page, title)).toBeVisible();

  await details(page).getByRole('button', { name: 'Delete task' }).click();
  await details(page).getByRole('button', { name: 'Delete', exact: true }).click();
  await expect(archivedRow(page, title)).toHaveCount(0);
  await expect.poll(() => cli(mainProject, ['show', String(id), '--json']).code).not.toBe(0);
  expect(listTasks(mainProject).some((task) => task.id === id)).toBe(false);
});
