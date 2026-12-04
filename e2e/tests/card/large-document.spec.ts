import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { expect, test as base, type Page } from '../../helpers/fixtures';
import { cliOk, mainProject, nextTaskId, resetBoard } from '../../helpers/cli';
import { startImageServer, type ImageServer } from '../../helpers/imageServer';
import { waitForSync } from '../../helpers/ui';
import { putDraft } from '../../helpers/drafts';

// A document near the 50,000-character limit is shown with a bounded page, and is edited and saved: a later save from
// a second page wins over an earlier one. The heaviest spec of the card: two pages hold the whole document.

const details = (page: Page) => page.getByRole('complementary', { name: 'Task details' });
const task = (page: Page, id: number) => page.getByRole('button', { name: new RegExp(`^#${id}(?!\\d)`) });

// Every test has a sample image server and a folder of its own, removed when it ends.
const test = base.extend<{ images: ImageServer; work: string }>({
  images: async ({}, use) => {
    const server = await startImageServer();
    await use(server);
    await server.close();
  },
  work: async ({}, use) => {
    const dir = mkdtempSync(path.join(os.tmpdir(), 'agent-board-e2e-pc-'));
    await use(dir);
    rmSync(dir, { recursive: true, force: true });
  },
});

/** A document near the 50,000-character limit with GFM, lists, code, Mermaid and an image. */
function bigDocument(origin: string): string {
  const head = [
    'Intro paragraph of the long document.',
    '',
    `![sample picture](${origin}/ok.png)`,
    '',
    '```mermaid',
    'flowchart TD',
    '  Start --> Finish',
    '```',
    '',
  ].join('\n');
  const section = (n: number) =>
    `## Section ${n}\n\nText ${n}.\n\n- a${n}\n- b${n}\n\n| x | y |\n|---|---|\n| ${n} | ${n} |\n\n\`\`\`\ncode ${n}\n\`\`\`\n\n`;
  let text = head;
  let n = 1;
  while (text.length + section(n).length < 49_900) text += section(n++);
  return `${text}Last line of the document.`;
}

test('a 50,000-character document is shown with a bounded page, and is edited and saved as before', async ({ page, images, work }) => {
  // The heaviest test of the suite: two pages hold the whole document. It takes 30 to 40 seconds on a CI runner, close to the default limit.
  test.slow();
  resetBoard(mainProject);
  const id = nextTaskId(mainProject);
  const file = path.join(work, 'big.md');
  const text = bigDocument(images.origin);
  expect(text.length).toBeGreaterThan(49_000);
  expect(text.length).toBeLessThanOrEqual(50_000);
  writeFileSync(file, text);
  // The document is close to the limit, so the card is a person's, which needs no condition in its front matter.
  cliOk(mainProject, ['add', 'Big document', '--desc-file', file, '--assignee', 'human']);
  await page.goto('/');
  await waitForSync(page);

  await task(page, id).click();
  const panel = details(page).getByRole('tabpanel');
  await expect(panel.getByText('Intro paragraph of the long document.')).toBeVisible();
  await expect(panel.getByRole('img', { name: 'sample picture' })).toBeVisible();
  await expect.poll(() => panel.getByRole('img', { name: 'sample picture' }).evaluate((img) => (img as HTMLImageElement).naturalWidth)).toBeGreaterThan(0);
  // The diagram near the top is drawn.
  await expect(panel.getByRole('button', { name: 'Enlarge diagram' })).toBeVisible({ timeout: 20_000 });
  await expect(panel.getByRole('heading', { name: 'Section 1', exact: true })).toBeVisible();
  await expect(panel.getByRole('table').first()).toBeVisible();

  // Only the blocks near the viewport are in the page: the drawer stays small, and the end is not there yet.
  const nodes = await details(page).evaluate((element) => element.querySelectorAll('*').length);
  expect(nodes).toBeLessThan(3_000);
  await expect(panel.getByText('Last line of the document.')).toHaveCount(0);
  // Scrolling to the end brings the end in.
  await panel.evaluate((element) => {
    element.scrollTop = element.scrollHeight;
  });
  await expect(panel.getByText('Last line of the document.')).toBeVisible({ timeout: 20_000 });

  // Edit and save: the dialog opens from the whole text, and a later save wins over an earlier one.
  await putDraft(id);
  await details(page).getByRole('button', { name: 'Open full screen (task)', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: new RegExp(`^#${id} Task preview`) });
  await expect(dialog).toBeVisible();
  await expect(dialog.getByText(new RegExp(`^${text.length.toLocaleString('en-US')} / 50,000`))).toBeVisible({ timeout: 30_000 });

  // A second page saves a title first.
  const second = await page.context().newPage();
  await second.goto('/');
  await waitForSync(second);
  await task(second, id).click();
  await details(second).getByRole('button', { name: 'Open full screen (task)', exact: true }).click();
  const secondDialog = second.getByRole('dialog', { name: new RegExp(`^#${id} Task preview`) });
  await secondDialog.getByRole('textbox', { name: 'Title', exact: true }).fill('Saved from the second page');
  await secondDialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(secondDialog).toHaveCount(0);
  await expect.poll(() => JSON.parse(cliOk(mainProject, ['show', String(id), '--json']).stdout).task.title).toBe('Saved from the second page');
  await second.close();

  // The first page saves later, from what it opened with: its title is the one that stays, and the text is kept whole.
  await dialog.getByRole('textbox', { name: 'Title', exact: true }).fill('Saved from the first page');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toHaveCount(0, { timeout: 30_000 });
  await expect.poll(() => JSON.parse(cliOk(mainProject, ['show', String(id), '--json']).stdout).task.title).toBe('Saved from the first page');
  const stored = JSON.parse(cliOk(mainProject, ['show', String(id), '--json']).stdout).task;
  expect(stored.body.trim()).toBe(text.trim());
  expect(stored.draft).toBe('human');
});
