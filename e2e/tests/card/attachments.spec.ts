import { readFileSync, writeFileSync } from 'node:fs';
import { cliOk, mainProject, nextTaskId, resetBoard } from '../../helpers/cli';
import { expect, test, type Page } from '../../helpers/fixtures';
import { waitForSync } from '../../helpers/ui';

// Image attachments of a card: one added with the CLI shows in the details and can be read back, and one added in
// the edit dialog is stored with the card.

const png = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgaPj/HwAEggJ/59habAAAAABJRU5ErkJggg==',
  'base64',
);

const details = (page: Page) => page.getByRole('complementary', { name: 'Task details' });
const task = (page: Page, id: number) => page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });

test.beforeEach(() => {
  resetBoard(mainProject);
});

test('an attachment added from the CLI appears in the detail list, and the CLI can read its bytes', async ({ page }, info) => {
  const id = nextTaskId(mainProject);
  cliOk(mainProject, ['add', 'Dropped image', '--assignee', 'human', '--actor', 'human']);
  const file = info.outputPath('cli.png');
  writeFileSync(file, png);
  cliOk(mainProject, ['attachment', 'add', String(id), '--file', file, '--actor', 'ai']);
  const saved = JSON.parse(cliOk(mainProject, ['show', String(id), '--json']).stdout).task;
  const output = info.outputPath('downloaded.png');
  cliOk(mainProject, ['attachment', 'get', String(id), saved.attachments[0].id, '--output', output]);
  expect(readFileSync(output)).toEqual(png);

  await page.goto('/');
  await waitForSync(page);
  await task(page, id).click();
  const list = details(page).getByRole('region', { name: 'Image attachments' });
  const preview = list.getByRole('button', { name: 'Preview cli.png' });
  await expect(preview).toHaveCount(1);
  // The image itself loads from the card's attachment route.
  await expect.poll(() => preview.getByRole('img').evaluate((image) => (image as HTMLImageElement).naturalWidth)).toBe(1);
});

test('an image added in the edit dialog is stored with the card', async ({ page }, info) => {
  const id = nextTaskId(mainProject);
  cliOk(mainProject, ['add', 'Image from the screen', '--assignee', 'human', '--actor', 'human']);
  const file = info.outputPath('screen.png');
  writeFileSync(file, png);
  await page.goto('/');
  await waitForSync(page);
  await task(page, id).click();
  await details(page).getByRole('button', { name: 'Open full screen (task)', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: new RegExp(`^#${id} Task preview`) });
  await expect(dialog).toBeVisible();
  // The image panel may be folded; its toggle is the "Attachments" button. The file input is hidden and has no name of its own.
  const fileInput = dialog.locator('input[type="file"]');
  if ((await fileInput.count()) === 0) await dialog.getByRole('button', { name: /^Attachments/ }).click();
  await fileInput.setInputFiles(file);
  await expect(dialog.getByRole('button', { name: 'Preview screen.png' })).toBeVisible();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toHaveCount(0);

  await expect.poll(() => JSON.parse(cliOk(mainProject, ['show', String(id), '--json']).stdout).task.attachments.length).toBe(1);
  const saved = JSON.parse(cliOk(mainProject, ['show', String(id), '--json']).stdout).task;
  const output = info.outputPath('stored.png');
  cliOk(mainProject, ['attachment', 'get', String(id), saved.attachments[0].id, '--output', output]);
  expect(readFileSync(output)).toEqual(png);
  await expect(details(page).getByRole('button', { name: 'Preview screen.png' })).toBeVisible();
});
